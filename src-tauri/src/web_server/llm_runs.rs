//! LLM run history: listing, run detail, and recorded prompt/response text.

use axum::extract::{Json, Path as AxumPath, Query, State};
use axum::http::{header, HeaderValue};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use std::sync::Arc;

use crate::errors::AppError;
use crate::services::llm_run_store;

use super::AppState;

#[derive(Deserialize)]
pub(super) struct LlmRunListQuery {
    limit: Option<usize>,
    kind: Option<String>,
}

/// List recorded LLM runs (newest first). Metadata only — never the prompt or
/// the raw response, so this stays cheap to poll.
pub(super) async fn llm_list_runs_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<LlmRunListQuery>,
) -> Result<Json<Vec<crate::models::llm_run::LlmRunSummary>>, AppError> {
    let runs = llm_run_store::list_llm_runs(
        &state.data_dir,
        query.limit.unwrap_or(50),
        query.kind.as_deref(),
    )?;
    Ok(Json(runs))
}

/// Full record for a single run, including references to its prompt/response
/// files. The file contents themselves are served by the two content routes.
pub(super) async fn llm_get_run_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<crate::models::llm_run::LlmRunRecord>, AppError> {
    let run = llm_run_store::get_llm_run(&state.data_dir, &id)?;
    Ok(Json(run))
}

fn text_response(content: String) -> Response {
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        content,
    )
        .into_response()
}

/// Read the prompt text recorded for a run (empty body when prompts were not
/// recorded, e.g. `record_llm_io = false`).
pub(super) async fn llm_run_prompt_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Response, AppError> {
    let run = llm_run_store::get_llm_run(&state.data_dir, &id)?;
    match run.prompt_file {
        Some(filename) => Ok(text_response(llm_run_store::read_run_content(
            &state.data_dir,
            &filename,
        )?)),
        None => Ok(text_response(String::new())),
    }
}

/// Read the raw LLM response recorded for a run (empty body when not recorded).
pub(super) async fn llm_run_response_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Response, AppError> {
    let run = llm_run_store::get_llm_run(&state.data_dir, &id)?;
    match run.response_file {
        Some(filename) => Ok(text_response(llm_run_store::read_run_content(
            &state.data_dir,
            &filename,
        )?)),
        None => Ok(text_response(String::new())),
    }
}
