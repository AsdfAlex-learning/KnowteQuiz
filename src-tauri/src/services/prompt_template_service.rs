//! User-editable prompt template sets persisted in `<data_dir>/prompt_templates.json`.
//!
//! The compile-time built-ins (`default` / `creative` / `strict`) stay in
//! `utils::prompt_templates`; this service layers user customisation on top:
//! saving a set with a built-in name stores an override for that name, saving a
//! new name stores a custom set. Deleting an override restores the built-in.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::errors::AppError;
use crate::services::storage;
use crate::utils::prompt_templates::{self, PromptTemplateSet};

const PROMPT_TEMPLATES_FILE: &str = "prompt_templates.json";

const MAX_NAME_LEN: usize = 64;

#[derive(Debug, Default, Serialize, Deserialize)]
struct PromptTemplatesFile {
    #[serde(default)]
    sets: Vec<PromptTemplateSet>,
}

fn load_stored_sets(data_dir: &Path) -> Result<Vec<PromptTemplateSet>, AppError> {
    match storage::read_json_path::<PromptTemplatesFile>(data_dir, PROMPT_TEMPLATES_FILE) {
        Ok(file) => Ok(file
            .sets
            .into_iter()
            .filter(|set| !set.name.trim().is_empty())
            .collect()),
        Err(AppError::NotFound(_)) => Ok(Vec::new()),
        Err(err) => Err(err),
    }
}

fn validate_set(set: &PromptTemplateSet) -> Result<(), AppError> {
    let name = set.name.trim();
    if name.is_empty() {
        return Err(AppError::InvalidInput(
            "Template set name must not be empty".to_string(),
        ));
    }
    if name.chars().count() > MAX_NAME_LEN {
        return Err(AppError::InvalidInput(format!(
            "Template set name must be at most {MAX_NAME_LEN} characters"
        )));
    }
    for (field, content) in [
        ("quiz_template", &set.quiz_template),
        (
            "diagnosis_initial_template",
            &set.diagnosis_initial_template,
        ),
        (
            "diagnosis_followup_template",
            &set.diagnosis_followup_template,
        ),
        ("diagnosis_report_template", &set.diagnosis_report_template),
    ] {
        if content.trim().is_empty() {
            return Err(AppError::InvalidInput(format!("{field} must not be empty")));
        }
    }
    Ok(())
}

/// All template sets available to the user: built-ins first (in stable order),
/// then custom sets in saved order. A stored entry with a built-in name
/// replaces that built-in's content and is flagged `customized`.
pub fn list_effective_sets(data_dir: &Path) -> Result<Vec<PromptTemplateSet>, AppError> {
    let mut effective = prompt_templates::builtin_template_sets();
    for entry in load_stored_sets(data_dir)? {
        if let Some(slot) = effective.iter_mut().find(|set| set.name == entry.name) {
            let mut override_set = entry;
            override_set.builtin = true;
            override_set.customized = true;
            *slot = override_set;
        } else {
            let mut custom_set = entry;
            custom_set.builtin = false;
            custom_set.customized = true;
            effective.push(custom_set);
        }
    }
    Ok(effective)
}

/// Upsert by name: a built-in name stores an override, a new name stores a
/// custom set. Name and label are normalised; the name cannot change on save.
pub fn save_set(data_dir: &Path, set: &PromptTemplateSet) -> Result<(), AppError> {
    validate_set(set)?;
    let mut stored = load_stored_sets(data_dir)?;
    let mut to_store = set.clone();
    to_store.name = set.name.trim().to_string();
    to_store.label = {
        let label = set.label.trim();
        if label.is_empty() {
            to_store.name.clone()
        } else {
            label.to_string()
        }
    };
    to_store.description = set.description.trim().to_string();
    if let Some(slot) = stored.iter_mut().find(|entry| entry.name == to_store.name) {
        *slot = to_store;
    } else {
        stored.push(to_store);
    }
    storage::write_json_path(
        data_dir,
        PROMPT_TEMPLATES_FILE,
        &PromptTemplatesFile { sets: stored },
    )
}

/// Removes the stored entry for `name` (custom set or built-in override).
/// Returns whether anything was removed; built-ins reappear as pristine.
pub fn delete_set(data_dir: &Path, name: &str) -> Result<bool, AppError> {
    let mut stored = load_stored_sets(data_dir)?;
    let before = stored.len();
    stored.retain(|entry| entry.name != name);
    if stored.len() == before {
        return Ok(false);
    }
    storage::write_json_path(
        data_dir,
        PROMPT_TEMPLATES_FILE,
        &PromptTemplatesFile { sets: stored },
    )?;
    Ok(true)
}

/// The set used for an LLM call: stored entry by name (custom set or
/// override), else the built-in of that name, else the `default` built-in.
/// Tolerates an unreadable template file by falling back to built-ins so a
/// corrupt file never blocks quiz generation; `list_effective_sets` surfaces
/// the error instead.
pub fn resolve_template_set(data_dir: &Path, name: &str) -> PromptTemplateSet {
    if let Ok(stored) = load_stored_sets(data_dir) {
        if let Some(set) = stored.into_iter().find(|entry| entry.name == name) {
            return set;
        }
    }
    prompt_templates::get_template_set(name)
        .unwrap_or_else(prompt_templates::get_default_template_set)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data_dir(test_name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir()
            .join("knowtequiz-prompt-template-tests")
            .join(test_name)
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).expect("test temp dir should be created");
        dir
    }

    fn custom_set(name: &str) -> PromptTemplateSet {
        PromptTemplateSet {
            name: name.to_string(),
            label: name.to_string(),
            description: "custom".to_string(),
            quiz_template: "quiz".to_string(),
            diagnosis_initial_template: "initial".to_string(),
            diagnosis_followup_template: "followup".to_string(),
            diagnosis_report_template: "report".to_string(),
            builtin: false,
            customized: false,
        }
    }

    #[test]
    fn save_and_list_roundtrip_appends_custom_sets_after_builtins() {
        let data_dir = temp_data_dir("save_and_list_roundtrip");
        save_set(&data_dir, &custom_set("my-set")).expect("save should succeed");

        let sets = list_effective_sets(&data_dir).expect("list should succeed");
        assert_eq!(sets.len(), 4, "three builtins plus one custom set");
        let names: Vec<&str> = sets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["default", "creative", "strict", "my-set"]);
        let custom = sets.last().expect("custom set appended");
        assert!(!custom.builtin);
        assert!(custom.customized);
    }

    #[test]
    fn saving_builtin_name_stores_an_override_and_delete_resets_it() {
        let data_dir = temp_data_dir("builtin_override");
        let mut override_set = custom_set("default");
        override_set.quiz_template = "overridden quiz".to_string();
        save_set(&data_dir, &override_set).expect("save should succeed");

        let sets = list_effective_sets(&data_dir).expect("list should succeed");
        let default_set = &sets[0];
        assert!(default_set.builtin);
        assert!(default_set.customized);
        assert_eq!(default_set.quiz_template, "overridden quiz");
        assert_eq!(sets.len(), 3, "an override must not add a new entry");

        assert!(delete_set(&data_dir, "default").expect("delete should succeed"));
        let sets = list_effective_sets(&data_dir).expect("list should succeed");
        assert!(!sets[0].customized, "builtin restored to pristine");
        assert_ne!(sets[0].quiz_template, "overridden quiz");
    }

    #[test]
    fn delete_custom_set_removes_it_and_reports_whether_something_changed() {
        let data_dir = temp_data_dir("delete_custom");
        save_set(&data_dir, &custom_set("my-set")).expect("save should succeed");
        assert!(delete_set(&data_dir, "my-set").expect("delete should succeed"));
        assert!(!delete_set(&data_dir, "my-set").expect("second delete should not fail"));
        assert!(list_effective_sets(&data_dir)
            .expect("list should succeed")
            .iter()
            .all(|set| set.name != "my-set"));
    }

    #[test]
    fn resolve_prefers_stored_entry_then_builtin_then_default() {
        let data_dir = temp_data_dir("resolve");
        assert_eq!(resolve_template_set(&data_dir, "creative").name, "creative");
        assert_eq!(resolve_template_set(&data_dir, "unknown").name, "default");

        save_set(&data_dir, &custom_set("my-set")).expect("save should succeed");
        assert_eq!(
            resolve_template_set(&data_dir, "my-set").quiz_template,
            "quiz"
        );
    }

    #[test]
    fn save_rejects_invalid_sets() {
        let data_dir = temp_data_dir("validation");
        let mut empty_name = custom_set("my-set");
        empty_name.name = "   ".to_string();
        assert!(save_set(&data_dir, &empty_name).is_err());

        let mut empty_quiz = custom_set("my-set");
        empty_quiz.quiz_template = "  ".to_string();
        assert!(save_set(&data_dir, &empty_quiz).is_err());

        let mut long_name = custom_set("my-set");
        long_name.name = "x".repeat(MAX_NAME_LEN + 1);
        assert!(save_set(&data_dir, &long_name).is_err());
    }

    #[test]
    fn save_trims_name_and_defaults_empty_label_to_name() {
        let data_dir = temp_data_dir("normalization");
        let mut set = custom_set("my-set");
        set.name = "  my-set  ".to_string();
        set.label = "   ".to_string();
        save_set(&data_dir, &set).expect("save should succeed");

        let sets = list_effective_sets(&data_dir).expect("list should succeed");
        let saved = sets.iter().find(|s| s.name == "my-set").expect("saved set");
        assert_eq!(saved.label, "my-set");
    }
}
