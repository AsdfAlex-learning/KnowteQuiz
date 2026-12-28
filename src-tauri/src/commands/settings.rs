use crate::errors::AppError;
use crate::models::mistake::{MistakeEntry, MistakeFilter};
use crate::models::settings::{LlmConfig, Settings};
use crate::services::llm_service::ConnectionTestResult;
use crate::services::llm_service::LlmCapabilities;
use crate::services::storage::{DataBackupResult, DataRestoreResult, DataStatus};
use crate::services::{
    config, llm_service, media_service, mistake_service, prompt_template_service, storage,
};
use crate::utils::blocking::blocking_call;
use crate::utils::prompt_templates::PromptTemplateSet;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn get_settings(app: AppHandle) -> Result<Settings, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    blocking_call("Get settings", move || config::get_settings_path(&data_dir)).await
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: Settings) -> Result<bool, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    blocking_call("Save settings", move || {
        config::save_settings_path(&data_dir, &settings)
    })
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn list_prompt_templates(app: AppHandle) -> Result<Vec<PromptTemplateSet>, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    blocking_call("List prompt templates", move || {
        prompt_template_service::list_effective_sets(&data_dir)
    })
    .await
}

#[tauri::command]
pub async fn save_prompt_template(
    app: AppHandle,
    template: PromptTemplateSet,
) -> Result<bool, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    blocking_call("Save prompt template", move || {
        prompt_template_service::save_set(&data_dir, &template)
    })
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn delete_prompt_template(app: AppHandle, name: String) -> Result<bool, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    blocking_call("Delete prompt template", move || {
        prompt_template_service::delete_set(&data_dir, &name)
    })
    .await
}

#[tauri::command]
pub async fn test_connection(
    app: AppHandle,
    llm: Option<LlmConfig>,
) -> Result<ConnectionTestResult, AppError> {
    // `Some` probes an edited-but-unsaved LLM config; `None` falls back to the
    // saved settings so existing callers keep working.
    let effective = match llm {
        Some(pending) => pending,
        None => {
            let data_dir = storage::get_data_dir(&app)?;
            config::get_settings_path(&data_dir)?.llm
        }
    };
    llm_service::test_connection(&effective).await
}

#[tauri::command]
pub async fn list_models(app: AppHandle, llm: Option<LlmConfig>) -> Result<Vec<String>, AppError> {
    // Probe the edited-but-unsaved config when provided; otherwise use the
    // saved settings so existing callers keep working.
    let effective = match llm {
        Some(pending) => pending,
        None => {
            let data_dir = storage::get_data_dir(&app)?;
            config::get_settings_path(&data_dir)?.llm
        }
    };
    llm_service::list_models(&effective).await
}

#[tauri::command]
pub async fn probe_llm(app: AppHandle) -> Result<LlmCapabilities, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    let settings = config::get_settings_path(&data_dir)?;
    let capabilities = llm_service::probe_capabilities(&settings.llm).await?;
    // Persist the probed capability so call_llm can trust it on later runs.
    let mut updated = settings;
    updated.llm.supports_response_format = Some(capabilities.supports_response_format);
    config::save_settings_path(&data_dir, &updated)?;
    Ok(capabilities)
}

#[tauri::command]
pub async fn backup_data(app: AppHandle) -> Result<DataBackupResult, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    blocking_call("Backup", move || storage::backup_data_files_path(&data_dir)).await
}

#[tauri::command]
pub async fn get_data_status(app: AppHandle) -> Result<DataStatus, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    blocking_call("Data status", move || storage::data_status_path(&data_dir)).await
}

#[tauri::command]
pub async fn restore_latest_backup(app: AppHandle) -> Result<DataRestoreResult, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    let result = blocking_call("Restore", move || {
        storage::restore_latest_backup_path(&data_dir)
    })
    .await?;

    // Drop sessions cached from the pre-restore snapshot so a late finish
    // cannot write stale data over the restored files.
    let sessions = app.state::<crate::commands::quiz::DiagnosisSessions>();
    if let Ok(mut sessions) = sessions.0.lock() {
        sessions.clear();
    }

    Ok(result)
}

#[tauri::command]
pub async fn save_mistake(app: AppHandle, entry: MistakeEntry) -> Result<MistakeEntry, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    blocking_call("Save mistake", move || {
        mistake_service::save_mistake(&data_dir, entry)
    })
    .await
}

#[tauri::command]
pub async fn load_mistakes(
    app: AppHandle,
    filter: Option<MistakeFilter>,
) -> Result<Vec<MistakeEntry>, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    let filter = filter.unwrap_or_default();
    blocking_call("Load mistakes", move || {
        mistake_service::load_mistakes(&data_dir, &filter)
    })
    .await
}

#[tauri::command]
pub async fn mark_mistake_reviewed(
    app: AppHandle,
    mistake_id: String,
    quality: u32,
) -> Result<bool, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    blocking_call("Mark mistake reviewed", move || {
        mistake_service::mark_mistake_reviewed(&data_dir, &mistake_id, quality)
    })
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn open_data_dir(app: AppHandle) -> Result<String, AppError> {
    let data_dir = storage::get_data_dir(&app)?;
    let path = data_dir.to_string_lossy().to_string();

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(&path)
            .spawn()
            .map_err(|e| AppError::Internal(format!("Failed to open data directory: {}", e)))?;
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&path)
            .spawn()
            .map_err(|e| AppError::Internal(format!("Failed to open data directory: {}", e)))?;
    }

    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&path)
            .spawn()
            .map_err(|e| AppError::Internal(format!("Failed to open data directory: {}", e)))?;
    }

    Ok(path)
}

#[tauri::command]
pub async fn save_media_file(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<media_service::MediaSaved, AppError> {
    let data_dir = storage::get_data_dir(&app)?;

    // The frontend sends the raw bytes as the invoke payload; kind and the
    // original file name (for extension validation) travel in headers.
    let kind = header_value(request.headers(), "x-kq-kind");
    let file_name = header_value(request.headers(), "x-kq-file-name");
    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes.to_vec(),
        tauri::ipc::InvokeBody::Json(_) => {
            return Err(AppError::InvalidInput(
                "Media upload must be sent as raw bytes".to_string(),
            ))
        }
    };

    blocking_call("Media save", move || {
        media_service::save_media_file(&data_dir, &kind, &file_name, &bytes)
    })
    .await
}

fn header_value(headers: &tauri::http::HeaderMap, name: &str) -> String {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string()
}
