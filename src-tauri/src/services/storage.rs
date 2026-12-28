use crate::errors::AppError;
use serde::{de::DeserializeOwned, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const APP_DATA_SUBDIR: &str = "knowtequiz";
/// Tauri bundle identifier; `app_data_dir()` resolves to
/// `<data_dir>/<identifier>`. Keep in sync with `tauri.conf.json`.
pub const APP_IDENTIFIER: &str = "com.knowtequiz.app";
const MANAGED_DATA_FILES: [&str; 10] = [
    "settings.json",
    "settings.json.bak",
    "mistakes.jsonl",
    "mistakes.jsonl.bak",
    "mistakes.json",
    "mistakes.json.bak",
    "index.json",
    "index.json.bak",
    "prompt_templates.json",
    "prompt_templates.json.bak",
];

/// User-data directories that belong in the same backup domain as the
/// managed JSON files. These are copied recursively rather than enumerated
/// file-by-file so newly created sessions and media are never silently lost.
const MANAGED_DATA_DIRS: [&str; 5] = ["media", "sessions", "exploration", "llm_runs", "debug"];

/// Marker written to a backup directory only after every managed file and
/// directory has been copied successfully. `latest_backup_dir` ignores
/// directories that still carry `.incomplete` (crash/interruption).
const BACKUP_COMPLETE_MARKER: &str = ".complete";
const BACKUP_INCOMPLETE_MARKER: &str = ".incomplete";
const PRE_RESTORE_DIR: &str = "pre-restore";
const BACKUP_RETENTION: usize = 10;
const PRE_RESTORE_RETENTION: usize = 5;
const MAX_BACKUP_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct DataBackupResult {
    pub backup_dir: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DataRestoreResult {
    pub backup_dir: String,
    pub pre_restore_backup_dir: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DataFileStatus {
    pub name: String,
    pub exists: bool,
    pub size_bytes: u64,
    pub modified_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DataStatus {
    pub data_dir: String,
    pub files: Vec<DataFileStatus>,
}

pub fn get_data_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::Internal(format!("Failed to get app data dir: {}", e)))?;
    let dir = data_dir.join(APP_DATA_SUBDIR);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Mirrors Tauri's `app_data_dir()` (`<data_dir>/<identifier>`) so the web
/// server resolves the same data directory without a Tauri runtime.
pub fn default_app_data_dir() -> Result<PathBuf, AppError> {
    dirs::data_dir()
        .map(|base| base.join(APP_IDENTIFIER).join(APP_DATA_SUBDIR))
        .ok_or_else(|| AppError::Internal("Failed to get data directory".to_string()))
}

/// Copy managed data files and session files from the legacy web-only data dir
/// (`<data_dir>/knowtequiz`) into `target_dir`, skipping files that already
/// exist there. Returns the number of files copied; safe to run repeatedly.
pub fn migrate_legacy_web_data(legacy_dir: &Path, target_dir: &Path) -> Result<usize, AppError> {
    if !legacy_dir.exists() || legacy_dir == target_dir {
        return Ok(0);
    }

    let mut copied = 0;
    for filename in MANAGED_DATA_FILES {
        let source = legacy_dir.join(filename);
        let target = target_dir.join(filename);
        if source.is_file() && !target.exists() {
            fs::create_dir_all(target_dir)?;
            fs::copy(&source, &target)?;
            copied += 1;
        }
    }

    for dirname in MANAGED_DATA_DIRS {
        copied += copy_dir_if_missing(&legacy_dir.join(dirname), &target_dir.join(dirname))?;
    }

    Ok(copied)
}

/// Copy a directory tree, skipping files that already exist in the target.
/// Symlinks and stale `.tmp` files are skipped so a migration cannot escape
/// the target directory or carry partial writes forward.
fn copy_dir_if_missing(source: &Path, target: &Path) -> Result<usize, AppError> {
    if !source.is_dir() {
        return Ok(0);
    }
    fs::create_dir_all(target)?;
    let mut copied = 0;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.ends_with(".tmp") {
            continue;
        }
        let source_path = entry.path();
        let target_path = target.join(&name);
        if file_type.is_dir() {
            copied += copy_dir_if_missing(&source_path, &target_path)?;
        } else if file_type.is_file() && !target_path.exists() {
            fs::copy(&source_path, &target_path)?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Recursively copy a directory, overwriting files in the target. Symlinks
/// and stale `.tmp` files are skipped so a backup cannot escape the data root
/// or capture a half-written file.
fn copy_dir_recursive(source: &Path, target: &Path) -> Result<usize, AppError> {
    if !source.is_dir() {
        return Ok(0);
    }
    fs::create_dir_all(target)?;
    let mut copied = 0;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let name = entry.file_name();
        if name.to_string_lossy().ends_with(".tmp") {
            continue;
        }
        let source_path = entry.path();
        let target_path = target.join(&name);
        if file_type.is_dir() {
            copied += copy_dir_recursive(&source_path, &target_path)?;
        } else if file_type.is_file() {
            fs::copy(&source_path, &target_path)?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Replace a managed data directory with its backup snapshot.
fn restore_dir(source: &Path, target: &Path) -> Result<usize, AppError> {
    if !source.is_dir() {
        return Ok(0);
    }
    if target.is_dir() {
        fs::remove_dir_all(target)?;
    } else if target.exists() {
        fs::remove_file(target)?;
    }
    copy_dir_recursive(source, target)
}

/// Aggregate size and newest mtime for a managed data directory.
fn dir_stats(path: &Path) -> Result<(u64, Option<chrono::DateTime<chrono::Utc>>), AppError> {
    fn walk(
        path: &Path,
        size: &mut u64,
        latest: &mut Option<std::time::SystemTime>,
    ) -> Result<(), AppError> {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                walk(&entry.path(), size, latest)?;
            } else if file_type.is_file() {
                let metadata = entry.metadata()?;
                *size += metadata.len();
                if let Ok(modified) = metadata.modified() {
                    if latest.is_none_or(|current| modified > current) {
                        *latest = Some(modified);
                    }
                }
            }
        }
        Ok(())
    }

    let mut size = 0u64;
    let mut latest = None;
    walk(path, &mut size, &mut latest)?;
    Ok((size, latest.map(chrono::DateTime::<chrono::Utc>::from)))
}

pub fn read_json_path<T: DeserializeOwned>(data_dir: &Path, filename: &str) -> Result<T, AppError> {
    let path = data_dir.join(filename);
    if !path.exists() {
        return read_json_backup_path(data_dir, filename)
            .ok_or_else(|| AppError::NotFound(format!("File not found: {}", filename)));
    }
    let content = fs::read_to_string(&path)?;
    match serde_json::from_str(&content) {
        Ok(data) => Ok(data),
        Err(parse_error) => read_json_backup_path(data_dir, filename).ok_or_else(|| {
            AppError::Internal(format!("Failed to parse {}: {}", filename, parse_error))
        }),
    }
}

/// Serializes atomic JSON writes. The `.tmp` path is fixed per filename, so
/// two concurrent writers of the same file would otherwise interleave and
/// corrupt the tmp→rename sequence. (`mistakes.jsonl` has its own file lock.)
static JSON_WRITE_LOCK: Mutex<()> = Mutex::new(());

pub fn write_json_path<T: Serialize>(
    data_dir: &Path,
    filename: &str,
    data: &T,
) -> Result<(), AppError> {
    let _guard = JSON_WRITE_LOCK
        .lock()
        .map_err(|_| AppError::Internal("JSON write lock poisoned".to_string()))?;

    let path = data_dir.join(filename);
    let tmp_path = data_dir.join(format!("{}.tmp", filename));
    let backup_path = data_dir.join(format!("{}.bak", filename));
    let content = serde_json::to_string_pretty(data)?;

    {
        let mut tmp_file = fs::File::create(&tmp_path)?;
        use std::io::Write;
        tmp_file.write_all(content.as_bytes())?;
        tmp_file.sync_all()?;
    }

    if path.exists() {
        // Never replace a good backup with a corrupt primary.
        let primary_is_valid = fs::read_to_string(&path)
            .ok()
            .and_then(|content| serde_json::from_str::<serde_json::Value>(&content).ok())
            .is_some();
        if primary_is_valid {
            fs::copy(&path, &backup_path)?;
        }
    }

    #[cfg(windows)]
    if path.exists() {
        // Windows rename does not replace an existing destination.
        fs::remove_file(&path)?;
    }

    fs::rename(&tmp_path, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        AppError::Internal(format!("Failed to replace {}: {}", filename, e))
    })
}

fn read_json_backup_path<T: DeserializeOwned>(data_dir: &Path, filename: &str) -> Option<T> {
    let backup_path = data_dir.join(format!("{}.bak", filename));
    let content = fs::read_to_string(backup_path).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn backup_data_files_path(data_dir: &Path) -> Result<DataBackupResult, AppError> {
    backup_data_files_into(data_dir, &data_dir.join("backups"))
}

/// Copy every managed file/directory into a new timestamped directory under
/// `parent`. The directory is marked `.incomplete` first and `.complete` last,
/// so a process interruption cannot turn a half-written snapshot into the
/// "latest" restore candidate. On any error the incomplete directory is
/// removed before the error is returned.
fn backup_data_files_into(data_dir: &Path, parent: &Path) -> Result<DataBackupResult, AppError> {
    fs::create_dir_all(data_dir)?;
    fs::create_dir_all(parent)?;
    let backup_dir = parent.join(format!(
        "{}-{}",
        chrono::Utc::now().format("%Y%m%d-%H%M%S"),
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    ));
    fs::create_dir_all(&backup_dir)?;
    fs::write(backup_dir.join(BACKUP_INCOMPLETE_MARKER), b"")?;

    let copy_result = (|| -> Result<Vec<String>, AppError> {
        let mut files = Vec::new();
        for filename in MANAGED_DATA_FILES {
            let source = data_dir.join(filename);
            if source.exists() {
                fs::copy(&source, backup_dir.join(filename))?;
                files.push(filename.to_string());
            }
        }
        for dirname in MANAGED_DATA_DIRS {
            let source = data_dir.join(dirname);
            if source.is_dir() {
                copy_dir_recursive(&source, &backup_dir.join(dirname))?;
                files.push(format!("{}/", dirname));
            }
        }
        files.sort();
        Ok(files)
    })();

    match copy_result {
        Ok(files) => {
            fs::remove_file(backup_dir.join(BACKUP_INCOMPLETE_MARKER))?;
            fs::write(
                backup_dir.join(BACKUP_COMPLETE_MARKER),
                chrono::Utc::now().to_rfc3339(),
            )?;
            let is_pre_restore =
                parent.file_name().and_then(|name| name.to_str()) == Some(PRE_RESTORE_DIR);
            prune_backups(
                parent,
                if is_pre_restore {
                    PRE_RESTORE_RETENTION
                } else {
                    BACKUP_RETENTION
                },
                if is_pre_restore {
                    None
                } else {
                    Some(PRE_RESTORE_DIR)
                },
            );
            Ok(DataBackupResult {
                backup_dir: backup_dir.to_string_lossy().to_string(),
                files,
            })
        }
        Err(error) => {
            let _ = fs::remove_dir_all(&backup_dir);
            Err(error)
        }
    }
}

/// Bound backup growth by both snapshot count and total bytes. Pre-restore
/// snapshots live in their own parent directory and are pruned independently.
fn prune_backups(parent: &Path, retention: usize, skip_name: Option<&str>) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .filter_map(|entry| {
            let name = entry.file_name();
            if skip_name.is_some_and(|skip| name.to_string_lossy() == skip) {
                return None;
            }
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            Some((modified, entry.path()))
        })
        .collect();
    candidates.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));

    while candidates.len() > retention {
        let (_, oldest) = candidates.remove(0);
        let _ = fs::remove_dir_all(oldest);
    }

    let mut total = candidates
        .iter()
        .filter_map(|(_, path)| dir_stats(path).ok().map(|(size, _)| size))
        .sum::<u64>();
    while total > MAX_BACKUP_BYTES && candidates.len() > 1 {
        let (_, oldest) = candidates.remove(0);
        if let Ok((size, _)) = dir_stats(&oldest) {
            total = total.saturating_sub(size);
        }
        let _ = fs::remove_dir_all(oldest);
    }
}

pub fn restore_latest_backup_path(data_dir: &Path) -> Result<DataRestoreResult, AppError> {
    let backup_dir = latest_backup_dir(data_dir)?;
    let pre_restore =
        backup_data_files_into(data_dir, &data_dir.join("backups").join(PRE_RESTORE_DIR))?;
    let pre_restore_dir = PathBuf::from(&pre_restore.backup_dir);

    let files = match restore_from_dir(&backup_dir, data_dir) {
        Ok(files) => files,
        Err(error) => {
            let rollback = restore_from_dir(&pre_restore_dir, data_dir);
            let rollback_status = if rollback.is_ok() {
                "rollback succeeded"
            } else {
                "rollback failed; pre-restore snapshot is preserved"
            };
            return Err(AppError::Internal(format!(
                "Restore failed: {error}; {rollback_status}; snapshot: {}",
                pre_restore_dir.display()
            )));
        }
    };

    if files.is_empty() {
        return Err(AppError::NotFound(format!(
            "No managed data files found in backup: {}",
            backup_dir.to_string_lossy()
        )));
    }

    Ok(DataRestoreResult {
        backup_dir: backup_dir.to_string_lossy().to_string(),
        pre_restore_backup_dir: pre_restore.backup_dir,
        files,
    })
}

fn restore_from_dir(backup_dir: &Path, data_dir: &Path) -> Result<Vec<String>, AppError> {
    let mut files = Vec::new();
    for filename in MANAGED_DATA_FILES {
        let source = backup_dir.join(filename);
        if source.exists() {
            fs::copy(&source, data_dir.join(filename))?;
            files.push(filename.to_string());
        }
    }
    for dirname in MANAGED_DATA_DIRS {
        let source = backup_dir.join(dirname);
        if source.is_dir() {
            restore_dir(&source, &data_dir.join(dirname))?;
            files.push(format!("{}/", dirname));
        }
    }
    files.sort();
    Ok(files)
}

fn latest_backup_dir(data_dir: &Path) -> Result<PathBuf, AppError> {
    let backups_dir = data_dir.join("backups");
    if !backups_dir.exists() {
        return Err(AppError::NotFound("No backup directory found".to_string()));
    }

    let mut complete = Vec::new();
    let mut legacy = Vec::new();
    for entry in fs::read_dir(&backups_dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if name == PRE_RESTORE_DIR {
            continue;
        }
        if path.join(BACKUP_INCOMPLETE_MARKER).exists() {
            continue;
        }
        if path.join(BACKUP_COMPLETE_MARKER).is_file() {
            complete.push(path);
        } else if has_managed_content(&path) {
            legacy.push(path);
        }
    }

    let mut candidates = if complete.is_empty() {
        legacy
    } else {
        complete
    };
    candidates.sort_by_key(|path| path.file_name().map(|name| name.to_os_string()));
    candidates
        .pop()
        .ok_or_else(|| AppError::NotFound("No backup snapshots found".to_string()))
}

fn has_managed_content(path: &Path) -> bool {
    MANAGED_DATA_FILES
        .iter()
        .any(|filename| path.join(filename).exists())
        || MANAGED_DATA_DIRS
            .iter()
            .any(|dirname| path.join(dirname).is_dir())
}

pub fn data_status_path(data_dir: &Path) -> Result<DataStatus, AppError> {
    fs::create_dir_all(data_dir)?;
    let mut files = Vec::new();

    for filename in MANAGED_DATA_FILES {
        let path = data_dir.join(filename);
        if path.exists() {
            let metadata = fs::metadata(&path)?;
            let modified_at = metadata
                .modified()
                .ok()
                .map(chrono::DateTime::<chrono::Utc>::from);
            files.push(DataFileStatus {
                name: filename.to_string(),
                exists: true,
                size_bytes: metadata.len(),
                modified_at,
            });
        } else {
            files.push(DataFileStatus {
                name: filename.to_string(),
                exists: false,
                size_bytes: 0,
                modified_at: None,
            });
        }
    }
    for dirname in MANAGED_DATA_DIRS {
        let path = data_dir.join(dirname);
        let (size_bytes, modified_at) = if path.is_dir() {
            let (size, latest) = dir_stats(&path)?;
            (size, latest)
        } else {
            (0, None)
        };
        files.push(DataFileStatus {
            name: format!("{}/", dirname),
            exists: path.is_dir(),
            size_bytes,
            modified_at,
        });
    }

    Ok(DataStatus {
        data_dir: data_dir.to_string_lossy().to_string(),
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct TestRecord {
        version: String,
        value: String,
    }

    fn temp_data_dir(test_name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("knowtequiz-storage-tests")
            .join(test_name)
            .join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&dir).expect("test temp dir should be created");
        dir
    }

    #[test]
    fn write_json_path_keeps_a_good_backup_when_primary_is_corrupt() {
        let dir = temp_data_dir("write_json_path_keeps_a_good_backup_when_primary_is_corrupt");
        write_json_path(
            &dir,
            "settings.json",
            &serde_json::json!({ "value": "good" }),
        )
        .expect("first write");
        write_json_path(
            &dir,
            "settings.json",
            &serde_json::json!({ "value": "new" }),
        )
        .expect("second write creates backup");
        fs::write(dir.join("settings.json"), "{ corrupt").expect("corrupt primary");

        write_json_path(
            &dir,
            "settings.json",
            &serde_json::json!({ "value": "newest" }),
        )
        .expect("third write");

        let backup: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(dir.join("settings.json.bak")).expect("backup"),
        )
        .expect("backup should be valid JSON");
        assert_eq!(backup["value"], "good");
    }

    #[test]
    fn backup_retention_keeps_the_newest_snapshots() {
        let dir = temp_data_dir("backup_retention_keeps_the_newest_snapshots");
        fs::write(dir.join("settings.json"), "settings").expect("settings");
        for _ in 0..12 {
            backup_data_files_path(&dir).expect("backup should succeed");
        }
        let snapshots = fs::read_dir(dir.join("backups"))
            .expect("backups dir")
            .flatten()
            .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
            .filter(|entry| entry.file_name() != std::ffi::OsStr::new(PRE_RESTORE_DIR))
            .count();
        assert_eq!(snapshots, BACKUP_RETENTION);
    }

    #[test]
    fn backup_and_restore_include_managed_directories() {
        let dir = temp_data_dir("backup_and_restore_include_managed_directories");
        fs::write(dir.join("settings.json"), "settings").expect("settings should be written");
        fs::create_dir_all(dir.join("media")).expect("media dir");
        fs::write(dir.join("media").join("wall.png"), "image").expect("media file");
        fs::create_dir_all(dir.join("sessions")).expect("sessions dir");
        fs::write(dir.join("sessions").join("s1.json"), "session").expect("diagnosis session");
        fs::create_dir_all(dir.join("exploration").join("sessions"))
            .expect("exploration sessions dir");
        fs::write(
            dir.join("exploration").join("sessions").join("e1.json"),
            "exploration",
        )
        .expect("exploration session");
        fs::create_dir_all(dir.join("llm_runs")).expect("llm runs dir");
        fs::write(dir.join("llm_runs").join("llm_runs.jsonl"), "run\n").expect("llm run");
        fs::create_dir_all(dir.join("debug")).expect("debug dir");
        fs::write(dir.join("debug").join("prompt.txt"), "prompt").expect("debug prompt");

        let backup = backup_data_files_path(&dir).expect("backup should succeed");
        let backup_dir = PathBuf::from(&backup.backup_dir);
        for dirname in ["media/", "sessions/", "exploration/", "llm_runs/", "debug/"] {
            assert!(
                backup.files.contains(&dirname.to_string()),
                "{dirname} should be listed in the backup"
            );
        }
        assert_eq!(
            fs::read_to_string(backup_dir.join("media").join("wall.png")).expect("media backup"),
            "image"
        );
        assert!(
            backup_dir
                .join("exploration")
                .join("sessions")
                .join("e1.json")
                .is_file(),
            "nested exploration session should be backed up"
        );

        fs::write(dir.join("media").join("new-after-backup.png"), "new")
            .expect("post-backup media");
        fs::write(dir.join("sessions").join("s1.json"), "changed").expect("changed session");

        let restored = restore_latest_backup_path(&dir).expect("restore should succeed");
        assert_eq!(
            fs::read_to_string(dir.join("media").join("wall.png")).expect("restored media"),
            "image"
        );
        assert!(
            !dir.join("media").join("new-after-backup.png").exists(),
            "post-backup media should be removed by a true restore"
        );
        assert_eq!(
            fs::read_to_string(dir.join("sessions").join("s1.json"))
                .expect("restored diagnosis session"),
            "session"
        );
        assert_eq!(
            fs::read_to_string(dir.join("exploration").join("sessions").join("e1.json"))
                .expect("restored exploration session"),
            "exploration"
        );
        assert_eq!(
            fs::read_to_string(dir.join("llm_runs").join("llm_runs.jsonl"))
                .expect("restored llm run"),
            "run\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join("debug").join("prompt.txt"))
                .expect("restored debug prompt"),
            "prompt"
        );

        let pre_restore = PathBuf::from(restored.pre_restore_backup_dir);
        assert!(
            pre_restore
                .join("media")
                .join("new-after-backup.png")
                .is_file(),
            "pre-restore snapshot should preserve the post-backup media"
        );
    }

    #[test]
    fn repeated_restore_never_selects_the_pre_restore_snapshot() {
        let dir = temp_data_dir("repeated_restore_never_selects_the_pre_restore_snapshot");
        fs::write(dir.join("settings.json"), "v1").expect("settings v1");
        let user_backup = backup_data_files_path(&dir).expect("user backup should succeed");

        let incomplete = dir.join("backups").join("99999999-999999-incomplete");
        fs::create_dir_all(&incomplete).expect("incomplete dir");
        fs::write(incomplete.join("settings.json"), "broken").expect("incomplete settings");
        fs::write(incomplete.join(BACKUP_INCOMPLETE_MARKER), b"").expect("incomplete marker");
        assert_eq!(
            latest_backup_dir(&dir).expect("latest backup"),
            PathBuf::from(&user_backup.backup_dir)
        );

        fs::write(dir.join("settings.json"), "v2").expect("settings v2");
        let first = restore_latest_backup_path(&dir).expect("first restore");
        assert_eq!(first.backup_dir, user_backup.backup_dir);
        assert_eq!(
            fs::read_to_string(dir.join("settings.json")).expect("restored v1"),
            "v1"
        );

        fs::write(dir.join("settings.json"), "v3").expect("settings v3");
        let second = restore_latest_backup_path(&dir).expect("second restore");
        assert_eq!(second.backup_dir, user_backup.backup_dir);
        assert_eq!(
            fs::read_to_string(dir.join("settings.json")).expect("restored v1 again"),
            "v1"
        );
        assert!(
            dir.join("backups").join(PRE_RESTORE_DIR).is_dir(),
            "pre-restore snapshots stay in their reserved directory"
        );
    }

    #[test]
    fn data_status_path_reports_managed_directories() {
        let dir = temp_data_dir("data_status_path_reports_managed_directories");
        fs::create_dir_all(dir.join("media")).expect("media dir");
        fs::write(dir.join("media").join("wall.png"), "12345").expect("media file");

        let status = data_status_path(&dir).expect("data status should load");
        let media = status
            .files
            .iter()
            .find(|file| file.name == "media/")
            .expect("media status should exist");
        assert!(media.exists);
        assert_eq!(media.size_bytes, 5);
        assert!(media.modified_at.is_some());

        let sessions = status
            .files
            .iter()
            .find(|file| file.name == "sessions/")
            .expect("sessions status should exist");
        assert!(!sessions.exists);
        assert_eq!(sessions.size_bytes, 0);
        assert!(sessions.modified_at.is_none());
    }

    #[test]
    fn write_json_path_preserves_previous_file_as_backup() {
        let dir = temp_data_dir("write_json_path_preserves_previous_file_as_backup");
        let first = TestRecord {
            version: "1".to_string(),
            value: "before".to_string(),
        };
        let second = TestRecord {
            version: "1".to_string(),
            value: "after".to_string(),
        };

        write_json_path(&dir, "settings.json", &first).expect("first write should succeed");
        write_json_path(&dir, "settings.json", &second).expect("second write should succeed");

        let current: TestRecord =
            read_json_path(&dir, "settings.json").expect("current file should be readable");
        let backup: TestRecord =
            read_json_path(&dir, "settings.json.bak").expect("backup file should be readable");

        assert_eq!(current, second);
        assert_eq!(backup, first);
        assert!(!dir.join("settings.json.tmp").exists());
    }

    #[test]
    fn write_json_path_serializes_concurrent_writers() {
        let dir = temp_data_dir("write_json_path_serializes_concurrent_writers");
        let handles: Vec<_> = (0..8)
            .map(|i| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    let record = TestRecord {
                        version: "1".to_string(),
                        value: format!("writer-{i}"),
                    };
                    write_json_path(&dir, "settings.json", &record)
                        .expect("concurrent write should succeed");
                })
            })
            .collect();
        for handle in handles {
            handle.join().expect("writer thread should not panic");
        }

        let final_record: TestRecord =
            read_json_path(&dir, "settings.json").expect("final file should parse");
        assert!(final_record.value.starts_with("writer-"));
        assert!(!dir.join("settings.json.tmp").exists());
        assert!(
            dir.join("settings.json.bak").exists(),
            "last replaced file should remain as backup"
        );
    }

    #[test]
    fn migrate_legacy_web_data_copies_missing_files_only() {
        let legacy = temp_data_dir("migrate_legacy_web_data_legacy");
        let target = temp_data_dir("migrate_legacy_web_data_target");
        fs::write(legacy.join("settings.json"), r#"{"legacy":true}"#)
            .expect("legacy settings should be written");
        fs::write(legacy.join("mistakes.jsonl"), "{}\n")
            .expect("legacy mistakes should be written");
        fs::create_dir_all(legacy.join("sessions")).expect("legacy sessions dir");
        fs::write(legacy.join("sessions").join("s1.json"), "{}")
            .expect("legacy session should be written");
        fs::write(target.join("settings.json"), r#"{"current":true}"#)
            .expect("current settings should be written");

        let copied = migrate_legacy_web_data(&legacy, &target).expect("migration should succeed");

        assert_eq!(copied, 2);
        assert_eq!(
            fs::read_to_string(target.join("settings.json")).expect("target settings intact"),
            r#"{"current":true}"#
        );
        assert_eq!(
            fs::read_to_string(target.join("mistakes.jsonl")).expect("mistakes copied"),
            "{}\n"
        );
        assert_eq!(
            fs::read_to_string(target.join("sessions").join("s1.json")).expect("session copied"),
            "{}"
        );

        let copied_again =
            migrate_legacy_web_data(&legacy, &target).expect("second migration should succeed");
        assert_eq!(copied_again, 0);
    }

    #[test]
    fn migrate_legacy_web_data_is_noop_without_legacy_dir() {
        let target = temp_data_dir("migrate_noop_target");
        let legacy = target.join("does-not-exist");

        let copied = migrate_legacy_web_data(&legacy, &target).expect("migration should succeed");

        assert_eq!(copied, 0);
    }

    #[test]
    fn read_json_path_recovers_from_backup_when_primary_is_corrupt() {
        let dir = temp_data_dir("read_json_path_recovers_from_backup_when_primary_is_corrupt");
        let backup = TestRecord {
            version: "1".to_string(),
            value: "safe copy".to_string(),
        };

        write_json_path(&dir, "mistakes.json.bak", &backup).expect("backup write should succeed");
        fs::write(dir.join("mistakes.json"), "{ not valid json")
            .expect("corrupt primary should be written");

        let recovered: TestRecord =
            read_json_path(&dir, "mistakes.json").expect("backup should be used");

        assert_eq!(recovered, backup);
    }

    #[test]
    fn backup_data_files_path_copies_existing_json_files_to_backup_dir() {
        let dir = temp_data_dir("backup_data_files_path_copies_existing_json_files_to_backup_dir");
        fs::write(dir.join("settings.json"), r#"{"theme":"dark"}"#)
            .expect("settings should be written");
        fs::write(dir.join("mistakes.json"), r#"[{"id":"m1"}]"#)
            .expect("mistakes should be written");
        fs::write(dir.join("index.json"), r#"{"notes":[]}"#).expect("index should be written");
        fs::write(dir.join("scratch.tmp"), "temporary").expect("unmanaged file should be written");

        let result = backup_data_files_path(&dir).expect("backup should succeed");

        assert!(result.backup_dir.contains("backups"));
        assert_eq!(
            result.files,
            vec!["index.json", "mistakes.json", "settings.json"]
        );
        let backup_dir = PathBuf::from(&result.backup_dir);
        assert_eq!(
            fs::read_to_string(backup_dir.join("settings.json"))
                .expect("settings backup should exist"),
            r#"{"theme":"dark"}"#
        );
        assert_eq!(
            fs::read_to_string(backup_dir.join("mistakes.json"))
                .expect("mistakes backup should exist"),
            r#"[{"id":"m1"}]"#
        );
        assert_eq!(
            fs::read_to_string(backup_dir.join("index.json")).expect("index backup should exist"),
            r#"{"notes":[]}"#
        );
        assert!(!backup_dir.join("scratch.tmp").exists());
    }

    #[test]
    fn data_status_path_reports_managed_file_sizes_and_missing_files() {
        let dir = temp_data_dir("data_status_path_reports_managed_file_sizes_and_missing_files");
        fs::write(dir.join("settings.json"), "12345").expect("settings should be written");
        fs::write(dir.join("mistakes.json"), "[]").expect("mistakes should be written");
        fs::write(dir.join("index.json"), "123").expect("index should be written");

        let status = data_status_path(&dir).expect("data status should load");

        assert_eq!(status.data_dir, dir.to_string_lossy());
        let settings = status
            .files
            .iter()
            .find(|file| file.name == "settings.json")
            .expect("settings status should exist");
        assert!(settings.exists);
        assert_eq!(settings.size_bytes, 5);
        assert!(settings.modified_at.is_some());

        let settings_backup = status
            .files
            .iter()
            .find(|file| file.name == "settings.json.bak")
            .expect("settings backup status should exist");
        assert!(!settings_backup.exists);
        assert_eq!(settings_backup.size_bytes, 0);
        assert!(settings_backup.modified_at.is_none());

        let index = status
            .files
            .iter()
            .find(|file| file.name == "index.json")
            .expect("index status should exist");
        assert!(index.exists);
        assert_eq!(index.size_bytes, 3);
        assert!(index.modified_at.is_some());
    }

    #[test]
    fn restore_latest_backup_path_restores_newest_backup_and_preserves_current_files() {
        let dir = temp_data_dir(
            "restore_latest_backup_path_restores_newest_backup_and_preserves_current_files",
        );
        fs::write(dir.join("settings.json"), "current-settings")
            .expect("current settings should be written");
        fs::write(dir.join("mistakes.json"), "current-mistakes")
            .expect("current mistakes should be written");

        let older = dir.join("backups").join("20260101-010000-old");
        let newer = dir.join("backups").join("20260201-010000-new");
        fs::create_dir_all(&older).expect("older backup should be created");
        fs::create_dir_all(&newer).expect("newer backup should be created");
        fs::write(older.join("settings.json"), "old-settings")
            .expect("older settings backup should be written");
        fs::write(newer.join("settings.json"), "new-settings")
            .expect("newer settings backup should be written");
        fs::write(newer.join("mistakes.json"), "new-mistakes")
            .expect("newer mistakes backup should be written");

        let result = restore_latest_backup_path(&dir).expect("latest backup should restore");

        assert_eq!(result.backup_dir, newer.to_string_lossy());
        assert_eq!(result.files, vec!["mistakes.json", "settings.json"]);
        assert_eq!(
            fs::read_to_string(dir.join("settings.json")).expect("settings should be restored"),
            "new-settings"
        );
        assert_eq!(
            fs::read_to_string(dir.join("mistakes.json")).expect("mistakes should be restored"),
            "new-mistakes"
        );

        let pre_restore_dir = PathBuf::from(result.pre_restore_backup_dir);
        assert_eq!(
            fs::read_to_string(pre_restore_dir.join("settings.json"))
                .expect("pre-restore settings backup should exist"),
            "current-settings"
        );
        assert_eq!(
            fs::read_to_string(pre_restore_dir.join("mistakes.json"))
                .expect("pre-restore mistakes backup should exist"),
            "current-mistakes"
        );
    }
}
