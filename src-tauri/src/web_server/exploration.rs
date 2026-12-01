//! Exploration-mode session endpoints (including the two SSE streams).

use axum::extract::{Json, Path as AxumPath, State};
use axum::response::sse::{Event, Sse};
use std::convert::Infallible;
use std::sync::Arc;
use tokio_stream::wrappers::UnboundedReceiverStream;
use tokio_stream::StreamExt;

use crate::errors::AppError;
use crate::models::exploration::{
    AsideExplorationRequest, AskExplorationRequest, ConfirmExplorationDomainsRequest,
    CreateExplorationSessionRequest, ExplorationSession, ExplorationSessionSummary,
    ImportExplorationRequest, SaveExplorationToVaultRequest,
};
use crate::services::exploration::engine::{self as exploration_engine, ExplorationStreamEvent};
use crate::services::exploration::export::{self as exploration_export, ExportResult};
use crate::services::exploration::session_store as exploration_store;
use crate::utils::blocking::blocking_call;

use super::AppState;

pub(super) async fn exploration_create_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateExplorationSessionRequest>,
) -> Result<Json<ExplorationSession>, AppError> {
    let data_dir = state.data_dir.clone();
    let session = blocking_call("Exploration create", move || {
        exploration_store::create_session(
            &data_dir,
            request.source_paths,
            request.title,
            request.baseline,
        )
    })
    .await?;
    Ok(Json(session))
}

pub(super) async fn exploration_list_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<ExplorationSessionSummary>>, AppError> {
    let data_dir = state.data_dir.clone();
    let rows = blocking_call("Exploration list", move || {
        exploration_store::list_sessions(&data_dir)
    })
    .await?;
    Ok(Json(rows))
}

pub(super) async fn exploration_get_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    let data_dir = state.data_dir.clone();
    let session = blocking_call("Exploration load", move || {
        exploration_store::load_session(&data_dir, &session_id)
    })
    .await?;
    Ok(Json(session))
}

pub(super) async fn exploration_delete_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<bool>, AppError> {
    let data_dir = state.data_dir.clone();
    blocking_call("Exploration delete", move || {
        exploration_store::delete_session(&data_dir, &session_id)
    })
    .await?;
    Ok(Json(true))
}

pub(super) async fn exploration_next_question_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session = exploration_engine::next_question(&state.data_dir, &session_id).await?;
    Ok(Json(session))
}

pub(super) async fn exploration_ask_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
    Json(request): Json<AskExplorationRequest>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session =
        exploration_engine::ask_turn(&state.data_dir, &session_id, &request.answer).await?;
    Ok(Json(session))
}

pub(super) async fn exploration_undo_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    Ok(Json(exploration_engine::undo(
        &state.data_dir,
        &session_id,
    )?))
}

pub(super) async fn exploration_redo_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    Ok(Json(exploration_engine::redo(
        &state.data_dir,
        &session_id,
    )?))
}

pub(super) async fn exploration_finish_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    Ok(Json(exploration_engine::finish_early(
        &state.data_dir,
        &session_id,
    )?))
}

pub(super) async fn exploration_skip_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session = exploration_engine::skip_concept(&state.data_dir, &session_id).await?;
    Ok(Json(session))
}

pub(super) async fn exploration_aside_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
    Json(request): Json<AsideExplorationRequest>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session =
        exploration_engine::ask_aside(&state.data_dir, &session_id, &request.question).await?;
    Ok(Json(session))
}

pub(super) async fn exploration_export_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExportResult>, AppError> {
    let session = exploration_store::load_session(&state.data_dir, &session_id)?;
    Ok(Json(exploration_export::export_session(
        &state.data_dir,
        &session,
    )?))
}

pub(super) async fn exploration_save_to_vault_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
    Json(request): Json<SaveExplorationToVaultRequest>,
) -> Result<Json<String>, AppError> {
    let session = exploration_store::load_session(&state.data_dir, &session_id)?;
    let path = exploration_export::save_to_vault(&state.data_dir, &session, &request.file_name)?;
    Ok(Json(path))
}

pub(super) async fn exploration_import_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ImportExplorationRequest>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session = exploration_export::import_session(
        &state.data_dir,
        &request.markdown,
        request.source_name,
    )?;
    Ok(Json(session))
}

pub(super) async fn exploration_continue_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session = exploration_export::continue_session(&state.data_dir, &session_id).await?;
    Ok(Json(session))
}

pub(super) async fn exploration_start_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<ExplorationStreamEvent>();
    let app_state = state.clone();
    tokio::spawn(async move {
        if let Err(err) =
            exploration_engine::initialize_session(&app_state.data_dir, &session_id, tx.clone())
                .await
        {
            let _ = tx.send(ExplorationStreamEvent::Error {
                message: err.to_string(),
            });
        }
    });

    let stream = UnboundedReceiverStream::new(rx).map(|event| {
        let data = serde_json::to_string(&event).unwrap_or_default();
        Ok::<_, Infallible>(Event::default().data(data))
    });

    Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::default())
}

pub(super) async fn exploration_confirm_domains_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
    Json(request): Json<ConfirmExplorationDomainsRequest>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<ExplorationStreamEvent>();
    let app_state = state.clone();
    tokio::spawn(async move {
        if let Err(err) = exploration_engine::confirm_domains(
            &app_state.data_dir,
            &session_id,
            request.domains,
            tx.clone(),
        )
        .await
        {
            let _ = tx.send(ExplorationStreamEvent::Error {
                message: err.to_string(),
            });
        }
    });

    let stream = UnboundedReceiverStream::new(rx).map(|event| {
        let data = serde_json::to_string(&event).unwrap_or_default();
        Ok::<_, Infallible>(Event::default().data(data))
    });

    Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::default())
}
