use crate::errors::AppError;
use crate::models::mistake::{MistakeEntry, MistakeFilter};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::Mutex;

const MISTAKES_FILE: &str = "mistakes.jsonl";
const MISTAKES_LEGACY_FILE: &str = "mistakes.json";

/// Serializes read-modify-write cycles on `mistakes.jsonl`.
///
/// `write_mistakes_jsonl` replaces the entire file, so two concurrent writers
/// would otherwise read the same state and one entry would be silently lost.
static MISTAKES_WRITE_LOCK: Mutex<()> = Mutex::new(());

fn lock_mistakes_write() -> Result<std::sync::MutexGuard<'static, ()>, AppError> {
    MISTAKES_WRITE_LOCK
        .lock()
        .map_err(|_| AppError::Internal("Mistake write lock poisoned".to_string()))
}

pub fn load_mistakes(
    data_dir: &Path,
    filter: &MistakeFilter,
) -> Result<Vec<MistakeEntry>, AppError> {
    // Serialize with writers so a legacy-json migration cannot race a save.
    let _guard = lock_mistakes_write()?;
    let mistakes = read_mistakes_or_empty(data_dir)?;
    Ok(filter_mistakes(&mistakes, filter))
}

pub fn save_mistake(data_dir: &Path, entry: MistakeEntry) -> Result<MistakeEntry, AppError> {
    let _guard = lock_mistakes_write()?;
    let mistakes = read_mistakes_or_empty(data_dir)?;
    let (updated, saved) = upsert_mistake(mistakes, entry);
    write_mistakes_jsonl(data_dir, &updated)?;
    Ok(saved)
}

pub fn mark_mistake_reviewed(
    data_dir: &Path,
    mistake_id: &str,
    quality: u32,
) -> Result<(), AppError> {
    if quality > 3 {
        return Err(AppError::InvalidInput(format!(
            "Invalid quality rating: {}",
            quality
        )));
    }
    let _guard = lock_mistakes_write()?;
    let mut mistakes = read_mistakes_or_empty(data_dir)?;
    let now = chrono::Utc::now();
    let mut found = false;
    for entry in &mut mistakes {
        if entry.id == mistake_id {
            entry.review_count += 1;
            entry.last_reviewed_at = Some(now.to_rfc3339());
            let (ef, iv, next_date) =
                sm2_update(entry.ease_factor, entry.interval_days, quality, now);
            entry.ease_factor = ef;
            entry.interval_days = iv;
            entry.next_review_date = Some(next_date);
            found = true;
            break;
        }
    }
    if !found {
        return Err(AppError::NotFound(format!(
            "Mistake {} not found",
            mistake_id
        )));
    }
    write_mistakes_jsonl(data_dir, &mistakes)
}

fn sm2_update(
    ease_factor: f64,
    interval_days: u32,
    quality: u32,
    now: chrono::DateTime<chrono::Utc>,
) -> (f64, u32, String) {
    let mut ef = ease_factor;
    let mut iv = interval_days;

    if quality == 0 {
        iv = 1;
        ef = (ef - 0.2).max(1.3);
    } else if quality == 1 {
        iv = (1).max((iv as f64 * 1.2).round() as u32);
        ef = (ef - 0.15).max(1.3);
    } else if quality == 2 {
        if iv == 0 {
            iv = 1;
        } else {
            iv = (iv as f64 * ef).round() as u32;
        }
    } else {
        if iv == 0 {
            iv = 4;
        } else {
            iv = (iv as f64 * ef * 1.3).round() as u32;
        }
        ef += 0.15;
    }

    let next = now + chrono::Duration::days(iv.into());
    let next_review_date = next.format("%Y-%m-%d").to_string();
    (ef, iv, next_review_date)
}

/// Read mistakes from jsonl file, migrating from legacy json if needed.
fn read_mistakes_or_empty(data_dir: &Path) -> Result<Vec<MistakeEntry>, AppError> {
    let jsonl_path = data_dir.join(MISTAKES_FILE);
    let json_path = data_dir.join(MISTAKES_LEGACY_FILE);

    // If jsonl exists, read it. A truncated/corrupt primary falls back to the
    // last good `.bak`; the recovered content is written back so the next read
    // does not have to recover again.
    if jsonl_path.exists() {
        match read_jsonl(&jsonl_path) {
            Ok(mistakes) => return Ok(mistakes),
            Err(primary_error) => {
                let backup_path = data_dir.join(format!("{}.bak", MISTAKES_FILE));
                if !backup_path.exists() {
                    return Err(primary_error);
                }
                let mistakes = read_jsonl(&backup_path).map_err(|backup_error| {
                    AppError::Internal(format!(
                        "{primary_error}; backup {} is also unreadable: {backup_error}",
                        backup_path.display()
                    ))
                })?;
                restore_jsonl_from_backup(&jsonl_path, &backup_path)?;
                return Ok(mistakes);
            }
        }
    }

    // If only legacy json exists, migrate it
    if json_path.exists() {
        let mistakes: Vec<MistakeEntry> =
            crate::services::storage::read_json_path(data_dir, MISTAKES_LEGACY_FILE)?;
        write_mistakes_jsonl(data_dir, &mistakes)?;
        // Remove legacy file after successful migration
        let _ = fs::remove_file(&json_path);
        let _ = fs::remove_file(data_dir.join(format!("{}.bak", MISTAKES_LEGACY_FILE)));
        return Ok(mistakes);
    }

    // No file at all
    Ok(vec![])
}

/// Read mistakes from a jsonl file (one JSON object per line).
fn read_jsonl(path: &Path) -> Result<Vec<MistakeEntry>, AppError> {
    let file = fs::File::open(path)
        .map_err(|e| AppError::Internal(format!("Failed to open {}: {}", path.display(), e)))?;
    let reader = BufReader::new(file);
    let mut mistakes = Vec::new();

    for (line_num, line) in reader.lines().enumerate() {
        let line = line.map_err(|e| {
            AppError::Internal(format!("Failed to read line {}: {}", line_num + 1, e))
        })?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let entry: MistakeEntry = serde_json::from_str(trimmed).map_err(|e| {
            AppError::Internal(format!("Failed to parse line {}: {}", line_num + 1, e))
        })?;
        mistakes.push(entry);
    }

    Ok(mistakes)
}

/// Write mistakes as jsonl (one JSON object per line) with atomic write.
fn restore_jsonl_from_backup(target: &Path, backup: &Path) -> Result<(), AppError> {
    let tmp = target.with_extension("jsonl.recover.tmp");
    fs::copy(backup, &tmp).map_err(|e| {
        AppError::Internal(format!(
            "Failed to copy mistake backup {}: {}",
            backup.display(),
            e
        ))
    })?;
    fs::rename(&tmp, target).map_err(|e| {
        AppError::Internal(format!(
            "Failed to restore mistakes from {}: {}",
            backup.display(),
            e
        ))
    })?;
    Ok(())
}

fn write_mistakes_jsonl(data_dir: &Path, mistakes: &[MistakeEntry]) -> Result<(), AppError> {
    let target = data_dir.join(MISTAKES_FILE);
    let tmp = data_dir.join(format!("{}.tmp", MISTAKES_FILE));

    // Build jsonl content
    let mut content = String::new();
    for entry in mistakes {
        let line = serde_json::to_string(entry).map_err(|e| {
            AppError::Internal(format!("Failed to serialize mistake {}: {}", entry.id, e))
        })?;
        content.push_str(&line);
        content.push('\n');
    }

    // Atomic write: tmp → sync → backup old → rename
    {
        let mut file = fs::File::create(&tmp).map_err(|e| {
            AppError::Internal(format!("Failed to create {}: {}", tmp.display(), e))
        })?;
        file.write_all(content.as_bytes())
            .map_err(|e| AppError::Internal(format!("Failed to write {}: {}", tmp.display(), e)))?;
        file.sync_all()
            .map_err(|e| AppError::Internal(format!("Failed to sync {}: {}", tmp.display(), e)))?;
    }

    // Backup existing, but never replace a good backup with a corrupt primary.
    if target.exists() {
        let bak = data_dir.join(format!("{}.bak", MISTAKES_FILE));
        if read_jsonl(&target).is_ok() {
            fs::copy(&target, &bak).map_err(|e| {
                AppError::Internal(format!("Failed to back up {}: {}", target.display(), e))
            })?;
        }
    }

    // Rename tmp → target
    fs::rename(&tmp, &target).map_err(|e| {
        AppError::Internal(format!(
            "Failed to rename {} to {}: {}",
            tmp.display(),
            target.display(),
            e
        ))
    })?;

    Ok(())
}

pub fn upsert_mistake(
    existing: Vec<MistakeEntry>,
    incoming: MistakeEntry,
) -> (Vec<MistakeEntry>, MistakeEntry) {
    let incoming_key = mistake_key(&incoming);
    let mut saved = incoming;
    if let Some(current) = existing
        .iter()
        .find(|entry| mistake_key(entry) == incoming_key)
    {
        saved = merge_mistake(current, saved);
    }

    let mut updated = Vec::with_capacity(existing.len() + 1);
    updated.push(saved.clone());
    updated.extend(
        existing
            .into_iter()
            .filter(|entry| mistake_key(entry) != incoming_key),
    );
    (updated, saved)
}

/// Re-saving the same question updates its content while preserving the
/// spaced-repetition history and stable identity of the existing row.
fn merge_mistake(existing: &MistakeEntry, incoming: MistakeEntry) -> MistakeEntry {
    MistakeEntry {
        id: existing.id.clone(),
        note_path: incoming.note_path,
        note_title: incoming.note_title,
        question: incoming.question,
        user_answer: incoming.user_answer,
        correct_answer: incoming.correct_answer,
        explanation: incoming.explanation,
        mode: incoming.mode,
        user_reasoning: incoming
            .user_reasoning
            .or_else(|| existing.user_reasoning.clone()),
        diagnosis: incoming.diagnosis.or_else(|| existing.diagnosis.clone()),
        created_at: existing.created_at.clone(),
        review_count: existing.review_count,
        last_reviewed_at: existing.last_reviewed_at.clone(),
        ease_factor: existing.ease_factor,
        interval_days: existing.interval_days,
        next_review_date: existing.next_review_date.clone(),
    }
}

pub fn filter_mistakes(mistakes: &[MistakeEntry], filter: &MistakeFilter) -> Vec<MistakeEntry> {
    let offset = filter.offset.unwrap_or(0) as usize;
    let limit = filter.limit.map(|value| value as usize);
    let search_lower = filter.search_text.as_ref().map(|s| s.to_lowercase());
    let blind_spot_tag_lower = filter.blind_spot_tag.as_ref().map(|s| s.to_lowercase());
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let mut filtered = mistakes
        .iter()
        .filter(|entry| {
            filter.mode.as_ref().is_none_or(|mode| {
                std::mem::discriminant(&entry.mode) == std::mem::discriminant(mode)
            })
        })
        .filter(|entry| {
            filter
                .note_path
                .as_ref()
                .is_none_or(|note_path| entry.note_path == *note_path)
        })
        .filter(|entry| {
            search_lower.as_ref().is_none_or(|needle| {
                entry.question.to_lowercase().contains(needle.as_str())
                    || entry.user_answer.to_lowercase().contains(needle.as_str())
                    || entry
                        .correct_answer
                        .to_lowercase()
                        .contains(needle.as_str())
                    || entry.explanation.to_lowercase().contains(needle.as_str())
                    || entry.note_title.to_lowercase().contains(needle.as_str())
            })
        })
        .filter(|entry| {
            blind_spot_tag_lower.as_ref().is_none_or(|needle| {
                entry.diagnosis.as_ref().is_some_and(|diagnosis| {
                    diagnosis
                        .final_report
                        .blind_spots
                        .iter()
                        .any(|spot| spot.tag.to_lowercase().contains(needle.as_str()))
                })
            })
        })
        .filter(|entry| {
            filter.due_only.is_none_or(|due_only| {
                if !due_only {
                    return true;
                }
                entry
                    .next_review_date
                    .as_ref()
                    .is_some_and(|date| date <= &today)
            })
        })
        .cloned()
        .collect::<Vec<_>>();

    filtered.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    let paged = filtered.into_iter().skip(offset);
    match limit {
        Some(limit) => paged.take(limit).collect(),
        None => paged.collect(),
    }
}

fn mistake_key(entry: &MistakeEntry) -> String {
    format!(
        "{}\u{1f}{}\u{1f}{:?}",
        entry.note_path.trim(),
        normalize_question(&entry.question),
        std::mem::discriminant(&entry.mode),
    )
}

fn normalize_question(question: &str) -> String {
    question.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::mistake::{MistakeEntry, MistakeFilter, MistakeMode};
    use std::path::PathBuf;

    fn temp_data_dir(test_name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("knowtequiz-mistake-service-tests")
            .join(test_name)
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).expect("test temp dir should be created");
        dir
    }

    fn mistake(
        id: &str,
        note_path: &str,
        question: &str,
        mode: MistakeMode,
        created_at: &str,
    ) -> MistakeEntry {
        MistakeEntry {
            id: id.to_string(),
            note_path: note_path.to_string(),
            note_title: "Note".to_string(),
            question: question.to_string(),
            user_answer: "A".to_string(),
            correct_answer: "B".to_string(),
            explanation: "Because.".to_string(),
            mode,
            user_reasoning: None,
            diagnosis: None,
            created_at: created_at.to_string(),
            review_count: 0,
            last_reviewed_at: None,
            ease_factor: 2.5,
            interval_days: 0,
            next_review_date: None,
        }
    }

    #[test]
    fn upsert_mistake_moves_duplicate_to_front_and_preserves_identity() {
        let existing = vec![
            mistake(
                "old",
                "/notes/rust.md",
                "What is ownership?",
                MistakeMode::Basic,
                "2026-01-01T00:00:00Z",
            ),
            mistake(
                "other",
                "/notes/vue.md",
                "What is ref?",
                MistakeMode::Basic,
                "2026-01-02T00:00:00Z",
            ),
        ];
        let incoming = mistake(
            "new",
            "/notes/rust.md",
            " What is ownership? ",
            MistakeMode::Basic,
            "2026-01-03T00:00:00Z",
        );

        let (updated, saved) = upsert_mistake(existing, incoming);

        assert_eq!(updated.len(), 2);
        assert_eq!(saved.id, "old", "stable identity is preserved");
        assert_eq!(updated[0].id, "old");
        assert_eq!(updated[1].id, "other");
    }

    #[test]
    fn filter_mistakes_applies_mode_note_path_offset_and_limit() {
        let mistakes = vec![
            mistake(
                "a",
                "/notes/rust.md",
                "A?",
                MistakeMode::Basic,
                "2026-01-04T00:00:00Z",
            ),
            mistake(
                "b",
                "/notes/rust.md",
                "B?",
                MistakeMode::Advanced,
                "2026-01-03T00:00:00Z",
            ),
            mistake(
                "c",
                "/notes/rust.md",
                "C?",
                MistakeMode::Advanced,
                "2026-01-02T00:00:00Z",
            ),
            mistake(
                "d",
                "/notes/vue.md",
                "D?",
                MistakeMode::Advanced,
                "2026-01-01T00:00:00Z",
            ),
        ];
        let filter = MistakeFilter {
            mode: Some(MistakeMode::Advanced),
            note_path: Some("/notes/rust.md".to_string()),
            search_text: None,
            blind_spot_tag: None,
            offset: Some(1),
            limit: Some(1),
            due_only: None,
        };

        let filtered = filter_mistakes(&mistakes, &filter);

        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "c");
    }

    #[test]
    fn load_mistakes_returns_empty_list_when_file_is_missing() {
        let dir = temp_data_dir("load_mistakes_returns_empty_list_when_file_is_missing");

        let mistakes = load_mistakes(&dir, &MistakeFilter::default())
            .expect("missing mistakes file should start empty");

        assert!(mistakes.is_empty());
    }

    #[test]
    fn load_mistakes_reports_corrupt_jsonl_without_overwriting_it() {
        let dir = temp_data_dir("load_mistakes_reports_corrupt_jsonl_without_overwriting_it");
        std::fs::write(dir.join(MISTAKES_FILE), "{ not valid json\n")
            .expect("corrupt mistakes file should be written");

        let error = load_mistakes(&dir, &MistakeFilter::default())
            .expect_err("corrupt mistakes file should not be treated as empty");

        assert!(error.to_string().contains("Failed to parse"));
    }

    #[test]
    fn load_mistakes_recovers_corrupt_jsonl_from_backup() {
        let dir = temp_data_dir("load_mistakes_recovers_corrupt_jsonl_from_backup");
        let first = mistake(
            "m1",
            "/notes/test.md",
            "First question?",
            MistakeMode::Basic,
            "2026-01-01T00:00:00Z",
        );
        let second = mistake(
            "m2",
            "/notes/test.md",
            "Second question?",
            MistakeMode::Basic,
            "2026-01-02T00:00:00Z",
        );
        save_mistake(&dir, first).expect("first save");
        save_mistake(&dir, second).expect("second save creates backup");
        std::fs::write(dir.join(MISTAKES_FILE), "{ corrupt\n")
            .expect("primary should be corrupted");

        let mistakes = load_mistakes(&dir, &MistakeFilter::default())
            .expect("corrupt primary should recover from backup");

        assert_eq!(mistakes.len(), 1);
        assert_eq!(mistakes[0].id, "m1");
        let restored = std::fs::read_to_string(dir.join(MISTAKES_FILE))
            .expect("recovered primary should exist");
        assert!(restored.contains("\"id\":\"m1\""));
    }

    #[test]
    fn load_mistakes_reports_when_primary_and_backup_are_both_corrupt() {
        let dir = temp_data_dir("load_mistakes_reports_when_primary_and_backup_are_both_corrupt");
        std::fs::write(dir.join(MISTAKES_FILE), "{ corrupt\n").expect("primary");
        std::fs::write(dir.join(format!("{}.bak", MISTAKES_FILE)), "also corrupt\n")
            .expect("backup");

        let error = load_mistakes(&dir, &MistakeFilter::default())
            .expect_err("both corrupt files should report an error");

        assert!(error.to_string().contains("backup"));
        assert!(error.to_string().contains("also unreadable"));
    }

    #[test]
    fn save_does_not_replace_a_good_backup_with_a_corrupt_primary() {
        let dir = temp_data_dir("save_does_not_replace_a_good_backup_with_a_corrupt_primary");
        let first = mistake(
            "m1",
            "/notes/test.md",
            "First question?",
            MistakeMode::Basic,
            "2026-01-01T00:00:00Z",
        );
        let serialized = serde_json::to_string(&first).expect("entry should serialize");
        std::fs::write(
            dir.join(format!("{}.bak", MISTAKES_FILE)),
            format!("{serialized}\n"),
        )
        .expect("good backup");
        std::fs::write(dir.join(MISTAKES_FILE), "{ corrupt\n").expect("corrupt primary");

        let second = mistake(
            "m2",
            "/notes/test.md",
            "Second question?",
            MistakeMode::Basic,
            "2026-01-02T00:00:00Z",
        );
        save_mistake(&dir, second).expect("save should recover and write");

        let backup = std::fs::read_to_string(dir.join(format!("{}.bak", MISTAKES_FILE)))
            .expect("backup should remain readable");
        assert!(backup.contains("\"id\":\"m1\""));
        assert!(!backup.contains("corrupt"));
    }

    #[test]
    fn save_mistake_writes_jsonl_format() {
        let dir = temp_data_dir("save_mistake_writes_jsonl_format");
        let entry = mistake(
            "m1",
            "/notes/test.md",
            "Question?",
            MistakeMode::Basic,
            "2026-01-01T00:00:00Z",
        );

        save_mistake(&dir, entry).expect("save should succeed");

        let content =
            std::fs::read_to_string(dir.join(MISTAKES_FILE)).expect("jsonl file should exist");
        // Each line should be valid JSON, no array wrapper
        let lines: Vec<&str> = content.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(lines.len(), 1);
        let parsed: MistakeEntry =
            serde_json::from_str(lines[0]).expect("line should be valid JSON");
        assert_eq!(parsed.id, "m1");
    }

    #[test]
    fn save_mistake_appends_new_entry() {
        let dir = temp_data_dir("save_mistake_appends_new_entry");
        let entry1 = mistake(
            "m1",
            "/notes/test.md",
            "Q1?",
            MistakeMode::Basic,
            "2026-01-01T00:00:00Z",
        );
        let entry2 = mistake(
            "m2",
            "/notes/test.md",
            "Q2?",
            MistakeMode::Basic,
            "2026-01-02T00:00:00Z",
        );

        save_mistake(&dir, entry1).expect("first save should succeed");
        save_mistake(&dir, entry2).expect("second save should succeed");

        let content = std::fs::read_to_string(dir.join(MISTAKES_FILE)).unwrap();
        let lines: Vec<&str> = content.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn migrate_legacy_json_to_jsonl() {
        let dir = temp_data_dir("migrate_legacy_json_to_jsonl");
        let entries = vec![
            mistake(
                "m1",
                "/notes/a.md",
                "Q1?",
                MistakeMode::Basic,
                "2026-01-01T00:00:00Z",
            ),
            mistake(
                "m2",
                "/notes/b.md",
                "Q2?",
                MistakeMode::Advanced,
                "2026-01-02T00:00:00Z",
            ),
        ];
        // Write as legacy JSON array
        let json = serde_json::to_string(&entries).unwrap();
        std::fs::write(dir.join(MISTAKES_LEGACY_FILE), json)
            .expect("legacy json should be written");

        let loaded =
            load_mistakes(&dir, &MistakeFilter::default()).expect("migration should succeed");

        assert_eq!(loaded.len(), 2);
        // filter_mistakes sorts by created_at descending — m2 (Jan 2) before m1 (Jan 1)
        assert_eq!(loaded[0].id, "m2");
        assert_eq!(loaded[1].id, "m1");
        // jsonl should now exist
        assert!(dir.join(MISTAKES_FILE).exists());
    }

    #[test]
    fn filter_mistakes_searches_across_question_answer_explanation_and_title() {
        let mistakes = [
            mistake(
                "a",
                "/notes/rust.md",
                "What is ownership?",
                MistakeMode::Basic,
                "2026-01-03T00:00:00Z",
            ),
            mistake(
                "b",
                "/notes/vue.md",
                "Explain reactivity",
                MistakeMode::Basic,
                "2026-01-02T00:00:00Z",
            ),
        ];
        // Set explanation on first entry
        let mut m1 = mistakes[0].clone();
        m1.explanation = "Ownership is a key Rust concept".to_string();
        let m2 = mistakes[1].clone();
        let all = vec![m1, m2];

        let filter = MistakeFilter {
            mode: None,
            note_path: None,
            search_text: Some("owner".to_string()),
            blind_spot_tag: None,
            offset: None,
            limit: None,
            due_only: None,
        };

        let filtered = filter_mistakes(&all, &filter);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "a");
    }

    #[test]
    fn filter_mistakes_filters_by_blind_spot_tag() {
        let mut ownership = mistake(
            "ownership",
            "/notes/rust.md",
            "What moves a String?",
            MistakeMode::Advanced,
            "2026-01-03T00:00:00Z",
        );
        ownership.diagnosis = Some(crate::models::mistake::DiagnosisContext {
            rounds: 1,
            conversation: vec![],
            final_report: crate::models::diagnosis::DiagnosisReport {
                summary: "Needs ownership review".to_string(),
                blind_spots: vec![crate::models::diagnosis::BlindSpot {
                    tag: "Ownership transfer".to_string(),
                    severity: "high".to_string(),
                    description: "Confuses move and copy".to_string(),
                    note_reference: "Ownership chapter".to_string(),
                    suggestion: "Review move semantics".to_string(),
                }],
                overall_level: "beginner".to_string(),
                next_steps: vec![],
            },
        });
        let borrowing = mistake(
            "borrowing",
            "/notes/rust.md",
            "What is a reference?",
            MistakeMode::Advanced,
            "2026-01-02T00:00:00Z",
        );

        let filter = MistakeFilter {
            mode: None,
            note_path: None,
            search_text: None,
            blind_spot_tag: Some("ownership".to_string()),
            offset: None,
            limit: None,
            due_only: None,
        };

        let filtered = filter_mistakes(&[ownership, borrowing], &filter);

        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "ownership");
    }

    fn fixed_utc_now() -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339("2026-01-01T23:30:00Z")
            .expect("fixed timestamp")
            .with_timezone(&chrono::Utc)
    }

    #[test]
    fn sm2_update_matches_shared_golden_vectors() {
        // Vectors are identical to src/utils/sm2.test.ts. Both sides compute
        // the next review date from UTC so a local timezone cannot shift it.
        let now = fixed_utc_now();

        // quality 0 (again): interval reset to 1, ef drops 0.2.
        let (ef, iv, next) = sm2_update(2.5, 3, 0, now);
        assert_eq!(ef, 2.3);
        assert_eq!(iv, 1);
        assert_eq!(next, "2026-01-02");

        // quality 1 (hard): interval ×1.2 (min 1), ef drops 0.15.
        let (ef, iv, next) = sm2_update(2.5, 3, 1, now);
        assert_eq!(ef, 2.35);
        assert_eq!(iv, 4);
        assert_eq!(next, "2026-01-05");

        // quality 2 (good): first success keeps ef, interval starts at 1.
        let (ef, iv, next) = sm2_update(2.5, 0, 2, now);
        assert_eq!(ef, 2.5);
        assert_eq!(iv, 1);
        assert_eq!(next, "2026-01-02");

        // quality 2 (good): interval × ef.
        let (ef, iv, next) = sm2_update(2.5, 3, 2, now);
        assert_eq!(ef, 2.5);
        assert_eq!(iv, 8);
        assert_eq!(next, "2026-01-09");

        // quality 3 (easy): first success jumps to 4, ef gains 0.15.
        let (ef, iv, next) = sm2_update(2.5, 0, 3, now);
        assert_eq!(ef, 2.65);
        assert_eq!(iv, 4);
        assert_eq!(next, "2026-01-05");

        // quality 3 (easy): interval × ef × 1.3.
        let (ef, iv, next) = sm2_update(2.5, 3, 3, now);
        assert_eq!(ef, 2.65);
        assert_eq!(iv, 10);
        assert_eq!(next, "2026-01-11");
    }

    #[test]
    fn sm2_update_clamps_ease_factor_floor_at_1_3() {
        let (ef, _, _) = sm2_update(1.35, 3, 0, fixed_utc_now());
        assert_eq!(ef, 1.3);

        let (ef, iv, _) = sm2_update(1.4, 10, 1, fixed_utc_now());
        assert_eq!(ef, 1.3);
        assert_eq!(iv, 12);
    }

    #[test]
    fn sm2_update_returns_utc_next_review_date() {
        let (_, iv, next) = sm2_update(2.5, 3, 2, fixed_utc_now());
        assert_eq!(iv, 8);
        assert_eq!(next, "2026-01-09");
        assert_eq!(next.len(), 10);
    }

    #[test]
    fn mark_mistake_reviewed_increments_review_count_and_sets_timestamp() {
        let dir = temp_data_dir("mark_mistake_reviewed_increments_review_count");
        let entry = mistake(
            "m1",
            "/notes/rust.md",
            "What is ownership?",
            MistakeMode::Basic,
            "2026-01-01T00:00:00Z",
        );
        save_mistake(&dir, entry).expect("save should succeed");

        mark_mistake_reviewed(&dir, "m1", 2).expect("mark reviewed should succeed");

        let mistakes = read_mistakes_or_empty(&dir).expect("read should succeed");
        assert_eq!(mistakes.len(), 1);
        assert_eq!(mistakes[0].review_count, 1);
        let timestamp = mistakes[0]
            .last_reviewed_at
            .as_deref()
            .expect("timestamp should be set");
        let parsed =
            chrono::DateTime::parse_from_rfc3339(timestamp).expect("timestamp should be RFC 3339");
        assert_eq!(parsed.offset().local_minus_utc(), 0);
        assert_eq!(mistakes[0].ease_factor, 2.5);
        assert_eq!(mistakes[0].interval_days, 1);
        assert!(mistakes[0].next_review_date.is_some());
    }

    #[test]
    fn save_mistake_preserves_sm2_progress_for_duplicate() {
        let dir = temp_data_dir("save_mistake_preserves_sm2_progress_for_duplicate");
        let original = mistake(
            "old",
            "/notes/rust.md",
            "What is ownership?",
            MistakeMode::Basic,
            "2026-01-01T00:00:00Z",
        );
        save_mistake(&dir, original).expect("initial save should succeed");
        mark_mistake_reviewed(&dir, "old", 2).expect("mark reviewed should succeed");
        let reviewed = read_mistakes_or_empty(&dir)
            .expect("read should succeed")
            .remove(0);

        let mut incoming = mistake(
            "new",
            "/notes/rust.md",
            "  What is ownership?  ",
            MistakeMode::Basic,
            "2026-01-03T00:00:00Z",
        );
        incoming.user_answer = "C".to_string();

        let saved = save_mistake(&dir, incoming).expect("duplicate save should succeed");

        assert_eq!(saved.id, "old", "existing id should be preserved");
        assert_eq!(saved.created_at, "2026-01-01T00:00:00Z");
        assert_eq!(saved.review_count, reviewed.review_count);
        assert_eq!(saved.ease_factor, reviewed.ease_factor);
        assert_eq!(saved.interval_days, reviewed.interval_days);
        assert_eq!(saved.next_review_date, reviewed.next_review_date);
        assert_eq!(saved.user_answer, "C", "content should update");

        let all = read_mistakes_or_empty(&dir).expect("read after duplicate should succeed");
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, "old");
    }

    #[test]
    fn mark_mistake_reviewed_returns_error_for_nonexistent_id() {
        let dir = temp_data_dir("mark_mistake_reviewed_returns_error_for_nonexistent_id");

        let result = mark_mistake_reviewed(&dir, "nonexistent", 2);

        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not found"));
    }

    #[test]
    fn save_mistake_appends_to_existing_jsonl() {
        let dir = temp_data_dir("save_mistake_appends_to_existing_jsonl");
        let entry1 = mistake(
            "m1",
            "/notes/a.md",
            "Q1?",
            MistakeMode::Basic,
            "2026-01-01T00:00:00Z",
        );
        let entry2 = mistake(
            "m2",
            "/notes/b.md",
            "Q2?",
            MistakeMode::Advanced,
            "2026-01-02T00:00:00Z",
        );

        save_mistake(&dir, entry1).expect("first save should succeed");
        save_mistake(&dir, entry2).expect("second save should succeed");

        let mistakes = read_mistakes_or_empty(&dir).expect("read should succeed");
        assert_eq!(mistakes.len(), 2);
        assert_eq!(mistakes[0].id, "m2"); // front = most recent
        assert_eq!(mistakes[1].id, "m1");
    }

    #[test]
    fn concurrent_saves_do_not_lose_entries() {
        let dir = temp_data_dir("concurrent_saves_do_not_lose_entries");

        // Every thread performs a full read-modify-write against the same file.
        // Without the write lock the last writer wins and entries are lost.
        std::thread::scope(|scope| {
            for index in 0..16 {
                let dir = dir.clone();
                scope.spawn(move || {
                    let entry = mistake(
                        &format!("m{index}"),
                        "/notes/concurrent.md",
                        &format!("Q{index}?"),
                        MistakeMode::Basic,
                        "2026-01-01T00:00:00Z",
                    );
                    save_mistake(&dir, entry).expect("concurrent save should succeed");
                });
            }
        });

        let mistakes = read_mistakes_or_empty(&dir).expect("read should succeed");
        assert_eq!(
            mistakes.len(),
            16,
            "every concurrent save must be persisted"
        );
    }
}
