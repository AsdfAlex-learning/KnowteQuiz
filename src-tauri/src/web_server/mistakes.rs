//! Error-book endpoints (list, save, spaced-repetition review).

use axum::extract::{Json, Query, State};
use serde::Deserialize;
use std::sync::Arc;

use crate::errors::AppError;
use crate::models::mistake::{MistakeEntry, MistakeFilter};
use crate::services::mistake_service;
use crate::utils::blocking::blocking_call;

use super::AppState;

pub(super) async fn load_mistakes_handler(
    State(state): State<Arc<AppState>>,
    Query(filter): Query<MistakeFilter>,
) -> Result<Json<Vec<MistakeEntry>>, AppError> {
    let data_dir = state.data_dir.clone();
    let mistakes = blocking_call("Load mistakes", move || {
        mistake_service::load_mistakes(&data_dir, &filter)
    })
    .await?;
    Ok(Json(mistakes))
}

pub(super) async fn save_mistake_handler(
    State(state): State<Arc<AppState>>,
    Json(entry): Json<MistakeEntry>,
) -> Result<Json<MistakeEntry>, AppError> {
    let data_dir = state.data_dir.clone();
    let saved = blocking_call("Save mistake", move || {
        mistake_service::save_mistake(&data_dir, entry)
    })
    .await?;
    Ok(Json(saved))
}

#[derive(Deserialize)]
pub(super) struct MarkMistakeReviewRequest {
    mistake_id: String,
    quality: u32,
}

pub(super) async fn mark_mistake_reviewed_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<MarkMistakeReviewRequest>,
) -> Result<Json<bool>, AppError> {
    let data_dir = state.data_dir.clone();
    blocking_call("Mark mistake reviewed", move || {
        mistake_service::mark_mistake_reviewed(&data_dir, &request.mistake_id, request.quality)
    })
    .await?;
    Ok(Json(true))
}
