//! Media upload/serving for notes (images, video, audio).

use axum::body::{Body, Bytes};
use axum::extract::{Json, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, Request};
use axum::response::Response;
use serde::Deserialize;
use std::sync::Arc;
use tower::util::ServiceExt;
use tower_http::services::ServeFile;

use crate::errors::AppError;
use crate::services::media_service;
use crate::utils::blocking::blocking_call;

use super::AppState;

#[derive(Deserialize)]
pub(super) struct SaveMediaQuery {
    kind: String,
    file_name: String,
}

pub(super) async fn save_media_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SaveMediaQuery>,
    body: Bytes,
) -> Result<Json<media_service::MediaSaved>, AppError> {
    let data_dir = state.data_dir.clone();
    let saved = blocking_call("Media save", move || {
        media_service::save_media_file(&data_dir, &query.kind, &query.file_name, &body)
    })
    .await?;
    Ok(Json(saved))
}

#[derive(Deserialize)]
pub(super) struct GetMediaQuery {
    name: String,
}

pub(super) async fn get_media_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<GetMediaQuery>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let data_dir = state.data_dir.clone();
    let name = query.name.clone();
    let path = blocking_call("Media lookup", move || {
        media_service::media_path_by_name(&data_dir, &name)
    })
    .await?;
    let mut request = Request::builder()
        .uri("/")
        .body(Body::empty())
        .map_err(|e| AppError::Internal(format!("Failed to build media request: {e}")))?;
    *request.headers_mut() = headers;
    let response = ServeFile::new(&path)
        .oneshot(request)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to serve media file: {e}")))?;
    let mut response = response.map(Body::new);
    let response_headers = response.headers_mut();
    response_headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(media_service::media_content_type(&query.name)),
    );
    response_headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    response_headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}
