//! Data directory backup/status endpoints and prompt template listing.

use axum::extract::{Json, State};
use std::sync::Arc;

use crate::errors::AppError;
use crate::services::storage;
use crate::utils::blocking::blocking_call;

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
) -> Result<Json<Vec<(String, String, String)>>, AppError> {
    Ok(Json(crate::utils::prompt_templates::list_template_sets()))
}
