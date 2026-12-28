//! Data directory backup/status endpoints and prompt template management.

use axum::extract::{Json, Path, State};
use std::sync::Arc;

use crate::errors::AppError;
use crate::services::storage;
use crate::utils::blocking::blocking_call;
use crate::utils::prompt_templates::PromptTemplateSet;

use super::AppState;

pub(super) async fn backup_data_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<storage::DataBackupResult>, AppError> {
    let data_dir = state.data_dir.clone();
    let result =
        blocking_call("Backup", move || storage::backup_data_files_path(&data_dir)).await?;
    Ok(Json(result))
}

pub(super) async fn data_status_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<storage::DataStatus>, AppError> {
    let data_dir = state.data_dir.clone();
    let result = blocking_call("Data status", move || storage::data_status_path(&data_dir)).await?;
    Ok(Json(result))
}

pub(super) async fn restore_latest_backup_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<storage::DataRestoreResult>, AppError> {
    let data_dir = state.data_dir.clone();
    let result = blocking_call("Restore", move || {
        storage::restore_latest_backup_path(&data_dir)
    })
    .await?;
    if let Ok(mut sessions) = state.diagnosis_sessions.lock() {
        sessions.clear();
    }
    Ok(Json(result))
}

pub(super) async fn list_prompt_templates_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<PromptTemplateSet>>, AppError> {
    let data_dir = state.data_dir.clone();
    let sets = blocking_call("List prompt templates", move || {
        crate::services::prompt_template_service::list_effective_sets(&data_dir)
    })
    .await?;
    Ok(Json(sets))
}

pub(super) async fn save_prompt_template_handler(
    State(state): State<Arc<AppState>>,
    Json(template): Json<PromptTemplateSet>,
) -> Result<Json<bool>, AppError> {
    let data_dir = state.data_dir.clone();
    blocking_call("Save prompt template", move || {
        crate::services::prompt_template_service::save_set(&data_dir, &template)
    })
    .await?;
    Ok(Json(true))
}

pub(super) async fn delete_prompt_template_handler(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<bool>, AppError> {
    let data_dir = state.data_dir.clone();
    let removed = blocking_call("Delete prompt template", move || {
        crate::services::prompt_template_service::delete_set(&data_dir, &name)
    })
    .await?;
    Ok(Json(removed))
}
