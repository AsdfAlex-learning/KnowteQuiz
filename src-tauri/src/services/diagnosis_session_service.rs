use crate::errors::AppError;
use crate::models::diagnosis::DiagnosisSession;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const SESSIONS_DIR: &str = "sessions";

// ── Shared session management ────────────────────────────────────────────────
// Used by both Tauri commands and Axum routes to avoid duplication.

/// Per-session turn guard shared by web and desktop runtimes. A session can
/// have only one LLM turn (initial, follow-up or report) in flight; two
/// concurrent read-modify-write cycles would otherwise overwrite each other.
static IN_FLIGHT_SESSIONS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

#[derive(Debug)]
pub struct SessionTurnGuard {
    key: String,
}

impl Drop for SessionTurnGuard {
    fn drop(&mut self) {
        if let Some(guard) = IN_FLIGHT_SESSIONS.get() {
            if let Ok(mut set) = guard.lock() {
                set.remove(&self.key);
            }
        }
    }
}

pub fn begin_session_turn(data_dir: &Path, session_id: &str) -> Result<SessionTurnGuard, AppError> {
    let key = format!("{}::{session_id}", data_dir.display());
    let in_flight = IN_FLIGHT_SESSIONS.get_or_init(|| Mutex::new(HashSet::new()));
    let mut set = in_flight
        .lock()
        .map_err(|_| AppError::Internal("Failed to lock diagnosis turns".to_string()))?;
    if !set.insert(key.clone()) {
        return Err(AppError::Conflict(format!(
            "Session {} already has a turn in flight",
            session_id
        )));
    }
    Ok(SessionTurnGuard { key })
}

/// Load a diagnosis session: first try the in-memory cache, then fall back to disk.
/// This is a peek: removing it here would let a follow-up started during the
/// initial LLM call make the initial result disappear.
pub fn load_from_cache_or_disk(
    sessions: &Mutex<HashMap<String, DiagnosisSession>>,
    data_dir: &Path,
    session_id: &str,
) -> Result<DiagnosisSession, AppError> {
    if let Ok(lock) = sessions.lock() {
        if let Some(session) = lock.get(session_id) {
            return Ok(session.clone());
        }
    }
    load_session(data_dir, session_id)
}

/// Cache a diagnosis session to disk and in-memory.
pub fn cache_session(
    sessions: &Mutex<HashMap<String, DiagnosisSession>>,
    data_dir: &Path,
    session: DiagnosisSession,
) -> Result<(), AppError> {
    save_session(data_dir, &session)?;
    let mut lock = sessions
        .lock()
        .map_err(|_| AppError::Internal("Failed to lock diagnosis sessions".to_string()))?;
    lock.insert(session.session_id.clone(), session);
    Ok(())
}

/// Discard (delete) a diagnosis session from disk and in-memory.
pub fn discard_session(
    sessions: &Mutex<HashMap<String, DiagnosisSession>>,
    data_dir: &Path,
    session_id: &str,
) -> Result<(), AppError> {
    delete_session(data_dir, session_id)?;
    let mut lock = sessions
        .lock()
        .map_err(|_| AppError::Internal("Failed to lock diagnosis sessions".to_string()))?;
    lock.remove(session_id);
    Ok(())
}

/// Finish a diagnosis session. The final report is persisted rather than
/// deleted: a dropped client connection must not make the report unrecoverable.
/// Expiry cleanup owns deletion.
pub fn finish_session(
    sessions: &Mutex<HashMap<String, DiagnosisSession>>,
    data_dir: &Path,
    session: DiagnosisSession,
) -> Result<(), AppError> {
    cache_session(sessions, data_dir, session)
}

// ── Low-level persistence ────────────────────────────────────────────────────

pub fn save_session(data_dir: &Path, session: &DiagnosisSession) -> Result<(), AppError> {
    let sessions_dir = sessions_dir(data_dir)?;
    let filename = session_filename(&session.session_id)?;
    crate::services::storage::write_json_path(&sessions_dir, &filename, session)
}

pub fn load_session(data_dir: &Path, session_id: &str) -> Result<DiagnosisSession, AppError> {
    let sessions_dir = sessions_dir(data_dir)?;
    let filename = session_filename(session_id)?;
    crate::services::storage::read_json_path(&sessions_dir, &filename)
}

pub fn delete_session(data_dir: &Path, session_id: &str) -> Result<(), AppError> {
    let sessions_dir = sessions_dir(data_dir)?;
    let filename = session_filename(session_id)?;
    let path = sessions_dir.join(filename);
    remove_file_if_exists(&path, session_id)
}

fn remove_file_if_exists(path: &Path, session_id: &str) -> Result<(), AppError> {
    if path.exists() {
        std::fs::remove_file(path).map_err(|err| {
            AppError::Internal(format!(
                "Failed to delete diagnosis session {}: {}",
                session_id, err
            ))
        })?;
    }
    Ok(())
}

#[derive(Clone, serde::Serialize)]
pub struct SessionCleanupResult {
    pub deleted_count: u32,
    pub remaining_count: u32,
}

pub fn cleanup_expired_sessions(
    data_dir: &Path,
    max_age_days: u32,
) -> Result<SessionCleanupResult, AppError> {
    let sessions_dir = sessions_dir(data_dir)?;
    let now = std::time::SystemTime::now();
    let cutoff = std::time::Duration::from_secs(max_age_days as u64 * 86400);

    let mut deleted = 0u32;
    let mut remaining = 0u32;

    let entries = std::fs::read_dir(&sessions_dir)
        .map_err(|e| AppError::Internal(format!("Failed to read sessions directory: {}", e)))?;

    for entry in entries {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let is_session = name.ends_with(".json");
        let is_aux = name.ends_with(".json.bak") || name.ends_with(".json.tmp");
        if !is_session && !is_aux {
            continue;
        }

        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let Ok(modified) = metadata.modified() else {
            continue;
        };

        let Ok(elapsed) = now.duration_since(modified) else {
            continue;
        };

        if is_session {
            if elapsed > cutoff {
                let id = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown");
                if remove_file_if_exists(&path, id).is_ok() {
                    deleted += 1;
                } else {
                    remaining += 1;
                }
            } else {
                remaining += 1;
            }
        } else if elapsed > cutoff {
            let _ = std::fs::remove_file(&path);
        }
    }

    Ok(SessionCleanupResult {
        deleted_count: deleted,
        remaining_count: remaining,
    })
}

fn sessions_dir(data_dir: &Path) -> Result<PathBuf, AppError> {
    let dir = data_dir.join(SESSIONS_DIR);
    std::fs::create_dir_all(&dir).map_err(|err| {
        AppError::Internal(format!("Failed to create diagnosis sessions dir: {}", err))
    })?;
    Ok(dir)
}

fn session_filename(session_id: &str) -> Result<String, AppError> {
    if session_id.trim().is_empty() || session_id.contains('/') || session_id.contains('\\') {
        return Err(AppError::InvalidInput(
            "Invalid diagnosis session id".to_string(),
        ));
    }
    Ok(format!("{}.json", session_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::diagnosis::{BlindSpot, DiagnosisRound};

    fn temp_data_dir(test_name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("knowtequiz-diagnosis-session-tests")
            .join(test_name)
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).expect("test temp dir should be created");
        dir
    }

    fn session(id: &str) -> DiagnosisSession {
        DiagnosisSession {
            session_id: id.to_string(),
            question: "What is ownership?".to_string(),
            user_answer: "A".to_string(),
            user_reasoning: "I thought move means copy.".to_string(),
            note_path: "D:/notes/rust.md".to_string(),
            note_content: "Ownership note".to_string(),
            conversation: vec![DiagnosisRound {
                role: "ai".to_string(),
                content: "You confused move and copy.".to_string(),
                blind_spots: vec![BlindSpot {
                    tag: "concept confusion".to_string(),
                    severity: "medium".to_string(),
                    description: "Move semantics were treated as cloning.".to_string(),
                    note_reference: "ownership.md".to_string(),
                    suggestion: "Review move examples.".to_string(),
                }],
                follow_up: Some("When does Rust clone?".to_string()),
                whiteboard_blocks: vec![],
            }],
            current_round: 1,
            max_rounds: 3,
            final_report: None,
        }
    }

    #[test]
    fn saved_session_can_be_loaded_from_disk_by_id() {
        let dir = temp_data_dir("saved_session_can_be_loaded_from_disk_by_id");
        let original = session("session-1");

        save_session(&dir, &original).expect("session should save");
        let loaded = load_session(&dir, "session-1").expect("session should load");

        assert_eq!(loaded.session_id, original.session_id);
        assert_eq!(loaded.question, original.question);
        assert_eq!(loaded.conversation.len(), 1);
        assert_eq!(
            loaded.conversation[0].blind_spots[0].tag,
            "concept confusion"
        );
    }

    #[test]
    fn cache_load_peeks_without_evicting_the_session() {
        let dir = temp_data_dir("cache_load_peeks_without_evicting_the_session");
        let sessions = Mutex::new(HashMap::new());
        let first = session("peek");
        cache_session(&sessions, &dir, first).expect("session should cache");

        let loaded = load_from_cache_or_disk(&sessions, &dir, "peek").expect("first peek");
        let again = load_from_cache_or_disk(&sessions, &dir, "peek").expect("second peek");

        assert_eq!(loaded.session_id, "peek");
        assert_eq!(again.session_id, "peek");
        assert_eq!(sessions.lock().expect("lock").len(), 1);
    }

    #[test]
    fn session_turn_guard_rejects_concurrent_turns_until_dropped() {
        let dir = temp_data_dir("session_turn_guard_rejects_concurrent_turns_until_dropped");
        let first = begin_session_turn(&dir, "guarded").expect("first turn should start");

        let second =
            begin_session_turn(&dir, "guarded").expect_err("second turn should be rejected");
        assert!(second.to_string().contains("already has a turn in flight"));

        drop(first);
        let third = begin_session_turn(&dir, "guarded").expect("guard should release on drop");
        drop(third);
    }

    #[test]
    fn finish_session_keeps_the_final_report_on_disk() {
        let dir = temp_data_dir("finish_session_keeps_the_final_report_on_disk");
        let sessions = Mutex::new(HashMap::new());
        let mut completed = session("reported");
        completed.final_report = Some(crate::models::diagnosis::DiagnosisReport {
            summary: "You confused move and copy.".to_string(),
            blind_spots: vec![],
            overall_level: "needs review".to_string(),
            next_steps: vec!["Review ownership.".to_string()],
        });

        finish_session(&sessions, &dir, completed).expect("finish should persist");

        let loaded = load_session(&dir, "reported").expect("report should remain on disk");
        assert_eq!(
            loaded.final_report.expect("report").summary,
            "You confused move and copy."
        );
        assert_eq!(sessions.lock().expect("lock").len(), 1);
    }

    #[test]
    fn cleanup_removes_sessions_older_than_cutoff() {
        let dir = temp_data_dir("cleanup_removes_sessions_older_than_cutoff");
        let old = session("old-session");
        save_session(&dir, &old).expect("old session should save");

        // Immediately after saving, cleanup with max_age_days=0 should NOT remove it
        // because max_age_days=0 means instant cutoff, i.e. anything is older
        let result = cleanup_expired_sessions(&dir, 0).expect("cleanup should succeed");
        assert!(
            result.deleted_count > 0,
            "session just created should be deleted with max_age=0"
        );
        assert_eq!(result.remaining_count, 0);

        let error = load_session(&dir, "old-session").expect_err("deleted session should not load");
        assert!(error.to_string().contains("File not found"));
    }

    #[test]
    fn cleanup_keeps_recent_sessions() {
        let dir = temp_data_dir("cleanup_keeps_recent_sessions");
        let recent = session("recent-session");
        save_session(&dir, &recent).expect("session should save");

        let result = cleanup_expired_sessions(&dir, 365).expect("cleanup should succeed");
        assert_eq!(result.deleted_count, 0);
        assert_eq!(result.remaining_count, 1);

        let loaded = load_session(&dir, "recent-session").expect("recent session should load");
        assert_eq!(loaded.session_id, "recent-session");
    }

    #[test]
    fn cleanup_skips_non_json_files_in_sessions_directory() {
        let dir = temp_data_dir("cleanup_skips_non_json_files");
        let session = session("keep-me");
        save_session(&dir, &session).expect("session should save");

        // Create a non-json file that should be ignored
        let readme = dir.join("sessions").join("README.txt");
        std::fs::write(&readme, "ignore me").expect("readme should write");

        let result = cleanup_expired_sessions(&dir, 0).expect("cleanup should succeed");
        assert_eq!(result.deleted_count, 1); // only the json session
        assert!(readme.exists(), "non-json files should not be touched");
    }

    #[test]
    fn cleanup_removes_old_session_backups_and_temps() {
        let dir = temp_data_dir("cleanup_removes_old_session_backups_and_temps");
        let session = session("with-backup");
        save_session(&dir, &session).expect("first save");
        save_session(&dir, &session).expect("second save creates .bak");
        let sessions_dir = dir.join("sessions");
        std::fs::write(sessions_dir.join("stale.json.tmp"), "partial")
            .expect("stale tmp should write");

        let result = cleanup_expired_sessions(&dir, 0).expect("cleanup should succeed");

        assert_eq!(result.deleted_count, 1, "only real sessions are counted");
        assert_eq!(result.remaining_count, 0);
        assert!(!sessions_dir.join("with-backup.json").exists());
        assert!(!sessions_dir.join("with-backup.json.bak").exists());
        assert!(!sessions_dir.join("stale.json.tmp").exists());
    }
}
