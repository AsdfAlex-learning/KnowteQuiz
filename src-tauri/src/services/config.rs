use crate::errors::AppError;
use crate::models::quiz::QuestionType;
use crate::models::settings::*;
use crate::services::storage;
use std::path::Path;

fn default_settings() -> Settings {
    Settings {
        version: "1.0.0".to_string(),
        ui_language: "zh-CN".to_string(),
        llm: LlmConfig {
            provider: "custom".to_string(),
            // Deliberately blank: readiness must come from a real connection
            // test (`verified_at`), never from a pre-filled address.
            base_url: String::new(),
            api_key: String::new(),
            model: "qwen2.5:7b".to_string(),
            max_tokens: 4096,
            temperature: 0.7,
            supports_response_format: None,
            record_llm_io: true,
            verified_at: None,
        },
        ui: UiLayoutContainer {
            layout: UiLayout {
                left_visible: true,
                right_visible: true,
                left_width: 280,
                right_width: 360,
            },
            last_mode: default_ui_mode(),
        },
        quiz: QuizDefaults {
            default_types: vec![QuestionType::Single, QuestionType::Short],
            default_language: "zh".to_string(),
            default_count: 5,
            default_mode: "basic".to_string(),
            default_difficulty: "medium".to_string(),
            prompt_template: "default".to_string(),
            advanced: AdvancedConfig {
                max_diagnosis_rounds: 3,
                require_reasoning: true,
                show_diagnosis_report: true,
            },
        },
        workspace: WorkspaceState::default(),
        theme_config: ThemeConfig::default(),
        exploration: ExplorationSettings::default(),
        whiteboard: WhiteboardSettings::default(),
        cors: crate::models::settings::CorsSettings::default(),
    }
}

pub fn get_settings_path(data_dir: &Path) -> Result<Settings, AppError> {
    match storage::read_json_path::<Settings>(data_dir, "settings.json") {
        Ok(settings) => Ok(settings),
        Err(AppError::NotFound(_)) => {
            let defaults = default_settings();
            storage::write_json_path(data_dir, "settings.json", &defaults)?;
            Ok(defaults)
        }
        Err(error) => Err(error),
    }
}

pub fn save_settings_path(data_dir: &Path, settings: &Settings) -> Result<(), AppError> {
    let mut effective = settings.clone();
    if let Ok(current) = get_settings_path(data_dir) {
        let endpoint_changed = match (
            crate::services::llm_service::normalize_base_url(&current.llm.base_url),
            crate::services::llm_service::normalize_base_url(&effective.llm.base_url),
        ) {
            (Ok(old), Ok(new)) => old != new,
            _ => true,
        };
        if endpoint_changed || current.llm.model != effective.llm.model {
            // A capability probe describes one model at one endpoint; it must
            // not follow the user to a different provider or model.
            effective.llm.supports_response_format = None;
        }
    }
    storage::write_json_path(data_dir, "settings.json", &effective)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data_dir(test_name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir()
            .join("knowtequiz-config-tests")
            .join(test_name)
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).expect("test temp dir should be created");
        dir
    }

    /// Shared, language-neutral settings schema. The frontend test
    /// (`src/types/settings.test.ts`) validates the same file, so a field
    /// added on one side only fails here.
    const SETTINGS_CONTRACT: &str = include_str!("../../../src/test/settings-contract.json");

    fn collect_shape(
        value: &serde_json::Value,
        prefix: &str,
        out: &mut std::collections::BTreeMap<String, String>,
    ) {
        match value {
            serde_json::Value::Object(map) if !map.is_empty() => {
                for (key, child) in map {
                    let path = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{prefix}.{key}")
                    };
                    collect_shape(child, &path, out);
                }
            }
            serde_json::Value::Object(_) => {
                out.insert(prefix.to_string(), "object".to_string());
            }
            serde_json::Value::Array(_) => {
                out.insert(prefix.to_string(), "array".to_string());
            }
            serde_json::Value::String(_) => {
                out.insert(prefix.to_string(), "string".to_string());
            }
            serde_json::Value::Number(_) => {
                out.insert(prefix.to_string(), "number".to_string());
            }
            serde_json::Value::Bool(_) => {
                out.insert(prefix.to_string(), "boolean".to_string());
            }
            serde_json::Value::Null => {
                out.insert(prefix.to_string(), "null".to_string());
            }
        }
    }

    #[test]
    fn serialized_settings_match_the_shared_schema_contract() {
        // Populate every optional field so the shape covers the whole schema,
        // not just the keys `None` happens to omit.
        let mut settings = default_settings();
        settings.llm.supports_response_format = Some(true);
        settings.llm.verified_at = Some("2026-01-01T00:00:00.000Z".to_string());
        settings.workspace.root_path = Some("/notes".to_string());
        settings.workspace.selected_path = Some("/notes/rust.md".to_string());
        settings.workspace.last_active_date = Some("2026-01-01".to_string());
        settings.theme_config.background_image = Some("bg.png".to_string());
        settings.theme_config.background_video = Some("bg.mp4".to_string());

        let value = serde_json::to_value(&settings).expect("settings should serialize");
        let mut actual = std::collections::BTreeMap::new();
        collect_shape(&value, "", &mut actual);

        let contract: serde_json::Value =
            serde_json::from_str(SETTINGS_CONTRACT).expect("contract should be valid json");
        let expected: std::collections::BTreeMap<String, String> =
            serde_json::from_value(contract["paths"].clone())
                .expect("contract paths should map paths to types");

        assert_eq!(
            actual, expected,
            "settings schema drifted from src/test/settings-contract.json"
        );
    }

    #[test]
    fn get_settings_path_preserves_old_settings_and_defaults_missing_workspace() {
        let dir = temp_data_dir(
            "get_settings_path_preserves_old_settings_and_defaults_missing_workspace",
        );
        let old_settings = serde_json::json!({
            "version": "1.0.0",
            "theme": "obsidian-dark",
            "llm": {
                "provider": "openai-compatible",
                "base_url": "http://localhost:11434/v1",
                "api_key": "",
                "model": "custom-model",
                "max_tokens": 4096,
                "temperature": 0.7
            },
            "ui": {
                "layout": {
                    "left_visible": true,
                    "right_visible": true,
                    "left_width": 280,
                    "right_width": 360
                }
            },
            "quiz": {
                "default_types": ["single", "short"],
                "default_language": "zh",
                "default_count": 5,
                "default_mode": "basic",
                "default_difficulty": "medium",
                "prompt_template": "default",
                "advanced": {
                    "max_diagnosis_rounds": 3,
                    "require_reasoning": true,
                    "show_diagnosis_report": true
                }
            }
        });
        std::fs::write(
            dir.join("settings.json"),
            serde_json::to_string_pretty(&old_settings).expect("settings json should serialize"),
        )
        .expect("old settings should be written");

        let settings = get_settings_path(&dir).expect("old settings should migrate");

        assert_eq!(settings.llm.model, "custom-model");
        assert_eq!(settings.workspace.root_path, None);
        assert!(settings.workspace.expanded_dirs.is_empty());
        assert_eq!(settings.workspace.selected_path, None);
        assert!(settings.workspace.scroll_positions.is_empty());
        assert_eq!(settings.ui.last_mode, "reader");
    }

    #[test]
    fn get_settings_path_creates_defaults_when_file_is_missing() {
        let dir = temp_data_dir("get_settings_path_creates_defaults_when_file_is_missing");

        let settings =
            get_settings_path(&dir).expect("missing settings file should be initialized");

        assert_eq!(settings.version, "1.0.0");
        assert_eq!(settings.ui_language, "zh-CN");
        assert_eq!(settings.exploration.default_baseline, 50);
        assert_eq!(settings.whiteboard.detail, "standard");
        assert!(dir.join("settings.json").exists());
    }

    #[test]
    fn get_settings_path_reports_corrupt_file_without_overwriting_it() {
        let dir = temp_data_dir("get_settings_path_reports_corrupt_file_without_overwriting_it");
        std::fs::write(dir.join("settings.json"), "{ not valid json")
            .expect("corrupt settings file should be written");

        let error = get_settings_path(&dir)
            .expect_err("corrupt settings should not be replaced with defaults");
        let content = std::fs::read_to_string(dir.join("settings.json"))
            .expect("settings file should still exist");

        assert!(error.to_string().contains("Failed to parse"));
        assert_eq!(content, "{ not valid json");
    }

    #[test]
    fn save_settings_path_creates_file_and_roundtrips() {
        let dir = temp_data_dir("save_settings_path_creates_file_and_roundtrips");
        let settings = default_settings();

        save_settings_path(&dir, &settings).expect("save should succeed");
        assert!(dir.join("settings.json").exists());

        let loaded = get_settings_path(&dir).expect("load after save should succeed");
        assert_eq!(loaded.version, settings.version);
        assert_eq!(loaded.ui_language, settings.ui_language);
        assert_eq!(loaded.llm.model, settings.llm.model);
        assert_eq!(loaded.quiz.default_count, settings.quiz.default_count);
        assert_eq!(loaded.ui.last_mode, "reader");
    }

    #[test]
    fn save_settings_path_roundtrips_exploration_mode() {
        let dir = temp_data_dir("save_settings_path_roundtrips_exploration_mode");
        let mut settings = default_settings();
        settings.ui.last_mode = "exploration".to_string();

        save_settings_path(&dir, &settings).expect("save should succeed");
        let loaded = get_settings_path(&dir).expect("load after save should succeed");

        assert_eq!(loaded.ui.last_mode, "exploration");
    }

    #[test]
    fn save_settings_path_overwrites_existing_file() {
        let dir = temp_data_dir("save_settings_path_overwrites_existing_file");
        let mut settings = default_settings();
        save_settings_path(&dir, &settings).expect("initial save should succeed");

        settings.llm.model = "custom-model".to_string();
        settings.quiz.default_count = 10;
        save_settings_path(&dir, &settings).expect("overwrite should succeed");

        let loaded = get_settings_path(&dir).expect("load after overwrite should succeed");
        assert_eq!(loaded.llm.model, "custom-model");
        assert_eq!(loaded.quiz.default_count, 10);
    }

    #[test]
    fn default_settings_match_cross_runtime_golden() {
        let golden: serde_json::Value =
            serde_json::from_str(include_str!("../../../src/test/settings-defaults.json"))
                .expect("shared defaults golden should be valid JSON");
        let actual = serde_json::to_value(default_settings()).expect("settings should serialize");

        for pointer in [
            "/version",
            "/ui_language",
            "/llm/base_url",
            "/llm/model",
            "/llm/max_tokens",
            "/llm/temperature",
            "/quiz/default_types",
            "/quiz/default_language",
            "/quiz/default_count",
            "/quiz/default_mode",
            "/quiz/default_difficulty",
            "/quiz/prompt_template",
            "/quiz/advanced/max_diagnosis_rounds",
            "/quiz/advanced/require_reasoning",
            "/quiz/advanced/show_diagnosis_report",
            "/theme_config/preset",
            "/theme_config/background_color",
            "/theme_config/accent_color",
            "/exploration/default_baseline",
            "/whiteboard/detail",
        ] {
            assert_eq!(
                actual.pointer(pointer),
                golden.pointer(pointer),
                "default settings diverged from the shared golden at {pointer}"
            );
        }
    }
}
