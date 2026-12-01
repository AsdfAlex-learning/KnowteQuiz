//! Note scanning, note reading and note-relative asset serving.

use axum::extract::{Json, Query, State};
use axum::http::{header, HeaderValue};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use std::path::Path;
use std::sync::Arc;

use crate::errors::AppError;
use crate::models::note::{DirectoryListing, NoteContent, NoteTreeNode};
use crate::services::{fs_service, note_service};

use super::AppState;

#[derive(Deserialize)]
pub(super) struct ScanNotesQuery {
    root_path: String,
}

#[derive(Deserialize)]
pub(super) struct ListDirectoriesQuery {
    #[serde(default)]
    path: Option<String>,
}

pub(super) async fn list_directories_handler(
    Query(query): Query<ListDirectoriesQuery>,
) -> Result<Json<DirectoryListing>, AppError> {
    let listing = crate::utils::blocking::blocking_call("Directory listing", move || {
        fs_service::list_directories(query.path.as_deref())
    })
    .await?;
    Ok(Json(listing))
}

pub(super) async fn scan_notes_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ScanNotesQuery>,
) -> Result<Json<Vec<NoteTreeNode>>, AppError> {
    let result = fs_service::scan_directory_with_index(&query.root_path, &state.data_dir).await?;
    Ok(Json(result))
}

#[derive(Deserialize)]
pub(super) struct ReadNoteQuery {
    pub(super) path: String,
}

#[derive(Deserialize)]
pub(super) struct ReadNoteAssetQuery {
    path: String,
}

pub(super) async fn read_note_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ReadNoteQuery>,
) -> Result<Json<NoteContent>, AppError> {
    let canonical = fs_service::resolve_note_path(&state.data_dir, &query.path).await?;
    if !fs_service::is_markdown_path(&canonical) {
        return Err(AppError::InvalidInput(format!(
            "Not a Markdown file: {}",
            query.path
        )));
    }
    let content = fs_service::read_file_content(&canonical.to_string_lossy()).await?;
    let result = note_service::extract_metadata(&content, &query.path);
    Ok(Json(result))
}

pub(super) async fn read_note_asset_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ReadNoteAssetQuery>,
) -> Result<Response, AppError> {
    let canonical = fs_service::resolve_note_path(&state.data_dir, &query.path).await?;
    let content_type = asset_content_type(&canonical)
        .ok_or_else(|| AppError::InvalidInput(format!("Unsupported asset type: {}", query.path)))?;
    let bytes = tokio::fs::read(&canonical).await.map_err(|err| {
        AppError::Internal(format!("Failed to read asset {}: {}", query.path, err))
    })?;

    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(content_type)),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        bytes,
    )
        .into_response())
}

pub(super) fn asset_content_type(path: &Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => Some("image/png"),
        Some("jpg") | Some("jpeg") => Some("image/jpeg"),
        Some("gif") => Some("image/gif"),
        Some("webp") => Some("image/webp"),
        Some("avif") => Some("image/avif"),
        Some("bmp") => Some("image/bmp"),
        Some("svg") => Some("image/svg+xml"),
        _ => None,
    }
}
