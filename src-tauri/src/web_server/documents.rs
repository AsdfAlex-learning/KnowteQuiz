//! Document (PDF/DOCX/PPTX/HTML) conversion endpoints.

use axum::extract::{Json, Query, State};
use serde::Deserialize;
use std::sync::Arc;

use crate::errors::AppError;
use crate::services::doc_parser;

use super::AppState;

#[derive(Deserialize)]
pub(super) struct ConvertDocumentBody {
    source_path: String,
}

#[derive(Deserialize)]
pub(super) struct DocumentStatusQuery {
    path: String,
}

/// Convert a document into a Markdown note next to its source.
pub(super) async fn convert_document_handler(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ConvertDocumentBody>,
) -> Result<Json<crate::models::doc_parse::ConvertOutcome>, AppError> {
    let resolved =
        crate::services::fs_service::resolve_note_path(&state.data_dir, &body.source_path).await?;
    let outcome = doc_parser::convert_document(&resolved.to_string_lossy()).await?;
    Ok(Json(outcome))
}

/// Whether a document has a converted note, and whether that note is stale.
pub(super) async fn document_status_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DocumentStatusQuery>,
) -> Result<Json<crate::models::doc_parse::DocumentStatus>, AppError> {
    let resolved =
        crate::services::fs_service::resolve_note_path(&state.data_dir, &query.path).await?;
    Ok(Json(doc_parser::document_status(&resolved)))
}
