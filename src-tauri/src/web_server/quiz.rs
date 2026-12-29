//! Quiz generation and Socratic diagnosis streaming endpoints, plus the
//! in-memory diagnosis-session helpers they share.

use axum::extract::{Json, Path as AxumPath, State};
use axum::response::sse::{Event, Sse};
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;
use tokio_stream::wrappers::UnboundedReceiverStream;
use tokio_stream::StreamExt;

use crate::errors::AppError;
use crate::models::diagnosis::{DiagnosisReport, DiagnosisSession};
use crate::models::quiz::QuizStreamParams;
use crate::services::{config, diagnosis_session_service, fs_service, note_service, quiz_engine};
use crate::utils::blocking::blocking_call;

use super::AppState;

pub(super) fn send_missing_session_error(
    tx: &UnboundedSender<quiz_engine::DiagnosisStreamEvent>,
    session_id: &str,
) {
    let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
        message: format!("Session {} not found", session_id),
    });
}

// ── Session management (delegated to shared service) ────────────────────────

pub(super) fn load_diagnosis_session(
    state: &AppState,
    session_id: &str,
) -> Result<DiagnosisSession, AppError> {
    diagnosis_session_service::load_from_cache_or_disk(
        &state.diagnosis_sessions,
        &state.data_dir,
        session_id,
    )
}

pub(super) fn cache_diagnosis_session(
    state: &AppState,
    session: DiagnosisSession,
) -> Result<(), AppError> {
    diagnosis_session_service::cache_session(&state.diagnosis_sessions, &state.data_dir, session)
}

pub(super) fn discard_diagnosis_session(
    state: &AppState,
    session_id: &str,
) -> Result<(), AppError> {
    diagnosis_session_service::discard_session(
        &state.diagnosis_sessions,
        &state.data_dir,
        session_id,
    )
}

pub(super) fn finish_diagnosis_session(
    state: &AppState,
    session: DiagnosisSession,
) -> Result<(), AppError> {
    diagnosis_session_service::finish_session(&state.diagnosis_sessions, &state.data_dir, session)
}

#[derive(serde::Deserialize)]
pub(super) struct ExtractKnowledgePointsBody {
    #[serde(default)]
    path: String,
    #[serde(default)]
    instruction: Option<String>,
}

pub(super) async fn extract_knowledge_points_handler(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ExtractKnowledgePointsBody>,
) -> Result<Json<Vec<String>>, AppError> {
    if body.path.trim().is_empty() {
        return Err(AppError::InvalidInput("path must not be empty".to_string()));
    }
    let topics = quiz_engine::extract_knowledge_points(
        &state.data_dir,
        &body.path,
        body.instruction.as_deref(),
    )
    .await?;
    Ok(Json(topics))
}

pub(super) async fn generate_quiz_handler(
    State(state): State<Arc<AppState>>,
    Json(params): Json<QuizStreamParams>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();

    // Validate required fields before spawning
    let mut validation_error: Option<String> = None;
    if params.count == 0 || params.count > 100 {
        validation_error = Some("count must be between 1 and 100".to_string());
    } else if params.path.trim().is_empty() {
        validation_error = Some("path must not be empty".to_string());
    }

    if let Some(err_msg) = validation_error {
        let _ = tx.send(quiz_engine::QuizStreamEvent::Error { message: err_msg });
    } else {
        let data_dir = state.data_dir.clone();
        let engine_tx = tx.clone();
        tokio::spawn(async move {
            if let Err(err) = quiz_engine::generate_quiz_stream(&data_dir, &params, engine_tx).await
            {
                let _ = tx.send(quiz_engine::QuizStreamEvent::Error {
                    message: err.to_string(),
                });
            }
        });
    }

    let stream = UnboundedReceiverStream::new(rx).map(|event| {
        let data = serde_json::to_string(&event).unwrap_or_default();
        Ok::<_, Infallible>(Event::default().data(data))
    });

    Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::default())
}

pub(super) async fn submit_diagnosis_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<serde_json::Value>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<quiz_engine::DiagnosisStreamEvent>();

    // Validate required fields
    let session_id = payload["session_id"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string());
    let question = payload["question"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string());
    let correct_answer = payload["correct_answer"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string());
    let user_answer = payload["user_answer"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string());
    let user_reasoning = payload["user_reasoning"].as_str().unwrap_or("").to_string();
    let note_path = payload["note_path"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string());

    // Check all required fields and send errors if any are missing
    let mut has_error = false;
    if session_id.is_none() {
        let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
            message: "Missing required field: session_id".to_string(),
        });
        has_error = true;
    }
    if question.is_none() {
        let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
            message: "Missing required field: question".to_string(),
        });
        has_error = true;
    }
    if correct_answer.is_none() {
        let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
            message: "Missing required field: correct_answer".to_string(),
        });
        has_error = true;
    }
    if user_answer.is_none() {
        let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
            message: "Missing required field: user_answer".to_string(),
        });
        has_error = true;
    }
    if note_path.is_none() {
        let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
            message: "Missing required field: note_path".to_string(),
        });
        has_error = true;
    }

    // Only spawn the task if all required fields are present
    if !has_error {
        let session_id = session_id.unwrap();
        let question = question.unwrap();
        let correct_answer = correct_answer.unwrap();
        let user_answer = user_answer.unwrap();
        let note_path = note_path.unwrap();
        let app_state = state.clone();

        let turn_guard =
            match diagnosis_session_service::begin_session_turn(&app_state.data_dir, &session_id) {
                Ok(guard) => Some(guard),
                Err(err) => {
                    let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
                        message: err.to_string(),
                    });
                    None
                }
            };

        if let Some(turn_guard) = turn_guard {
            let session_result: Result<DiagnosisSession, AppError> = async {
                let resolved =
                    fs_service::resolve_note_path(&app_state.data_dir, &note_path).await?;
                let note_content =
                    fs_service::read_file_content(&resolved.to_string_lossy()).await?;
                let note_body = note_service::extract_body_content(&note_content);
                let settings = config::get_settings_path(&app_state.data_dir)?;
                Ok(DiagnosisSession {
                    session_id: session_id.clone(),
                    question: question.clone(),
                    user_answer: user_answer.clone(),
                    user_reasoning: user_reasoning.clone(),
                    note_path: note_path.clone(),
                    note_content: note_body.chars().take(8000).collect(),
                    conversation: vec![],
                    current_round: 0,
                    max_rounds: settings.quiz.advanced.max_diagnosis_rounds,
                    final_report: None,
                })
            }
            .await;

            match session_result {
                Err(err) => {
                    let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
                        message: err.to_string(),
                    });
                }
                Ok(session) => match cache_diagnosis_session(&app_state, session) {
                    Err(err) => {
                        let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
                            message: err.to_string(),
                        });
                    }
                    Ok(()) => {
                        tokio::spawn(async move {
                            let _turn_guard = turn_guard;
                            match quiz_engine::submit_diagnosis_initial(
                                &app_state.data_dir,
                                &question,
                                &correct_answer,
                                &user_answer,
                                &user_reasoning,
                                &note_path,
                                tx.clone(),
                            )
                            .await
                            {
                                Ok(initial_round) => {
                                    let updated_session = if let Ok(mut sessions_lock) =
                                        app_state.diagnosis_sessions.lock()
                                    {
                                        sessions_lock.get_mut(&session_id).map(|session| {
                                            session.conversation.push(initial_round);
                                            session.clone()
                                        })
                                    } else {
                                        None
                                    };

                                    if let Some(session) = updated_session {
                                        if let Err(err) = diagnosis_session_service::save_session(
                                            &app_state.data_dir,
                                            &session,
                                        ) {
                                            let _ =
                                                tx.send(quiz_engine::DiagnosisStreamEvent::Error {
                                                    message: err.to_string(),
                                                });
                                        }
                                    }
                                }
                                Err(err) => {
                                    let _ = discard_diagnosis_session(&app_state, &session_id);
                                    let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
                                        message: err.to_string(),
                                    });
                                }
                            }
                        });
                    }
                },
            }
        }
    }

    let stream = UnboundedReceiverStream::new(rx).map(|event| {
        let data = serde_json::to_string(&event).unwrap_or_default();
        Ok::<_, Infallible>(Event::default().data(data))
    });

    Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::default())
}

pub(super) async fn diagnose_follow_up_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
    Json(payload): Json<serde_json::Value>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<quiz_engine::DiagnosisStreamEvent>();

    let user_reply = payload["user_reply"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string());

    if let Some(user_reply) = user_reply {
        let app_state = state.clone();

        tokio::spawn(async move {
            let turn_guard = match diagnosis_session_service::begin_session_turn(
                &app_state.data_dir,
                &session_id,
            ) {
                Ok(guard) => guard,
                Err(err) => {
                    let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
                        message: err.to_string(),
                    });
                    return;
                }
            };
            let _turn_guard = turn_guard;
            let mut session = match load_diagnosis_session(&app_state, &session_id) {
                Ok(session) => session,
                Err(_) => {
                    send_missing_session_error(&tx, &session_id);
                    return;
                }
            };

            if let Err(err) = quiz_engine::diagnose_follow_up(
                &app_state.data_dir,
                &mut session,
                &user_reply,
                tx.clone(),
            )
            .await
            {
                let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
                    message: err.to_string(),
                });
                let _ = cache_diagnosis_session(&app_state, session);
                return;
            }

            if let Err(err) = finish_diagnosis_session(&app_state, session) {
                let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
                    message: err.to_string(),
                });
            }
        });
    } else {
        let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
            message: "Missing required field: user_reply".to_string(),
        });
    }

    let stream = UnboundedReceiverStream::new(rx).map(|event| {
        let data = serde_json::to_string(&event).unwrap_or_default();
        Ok::<_, Infallible>(Event::default().data(data))
    });

    Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::default())
}

pub(super) async fn report_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<DiagnosisReport>, AppError> {
    let session = load_diagnosis_session(&state, &session_id)
        .map_err(|_| AppError::NotFound(format!("Session {} not found", session_id)))?;
    session
        .final_report
        .map(Json)
        .ok_or_else(|| AppError::Conflict("Diagnosis report is not ready".to_string()))
}

pub(super) async fn generate_report_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<DiagnosisReport>, AppError> {
    let _turn_guard = diagnosis_session_service::begin_session_turn(&state.data_dir, &session_id)?;
    let mut session = load_diagnosis_session(&state, &session_id)
        .map_err(|_| AppError::NotFound(format!("Session {} not found", session_id)))?;

    if let Some(report) = &session.final_report {
        finish_diagnosis_session(&state, session.clone())?;
        Ok(Json(report.clone()))
    } else {
        let report = quiz_engine::generate_diagnosis_report(&state.data_dir, &session).await?;
        session.final_report = Some(report.clone());
        finish_diagnosis_session(&state, session)?;
        Ok(Json(report))
    }
}

pub(super) async fn cleanup_sessions_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<diagnosis_session_service::SessionCleanupResult>, AppError> {
    let data_dir = state.data_dir.clone();
    let result = blocking_call("Session cleanup", move || {
        diagnosis_session_service::cleanup_expired_sessions(&data_dir, 7)
    })
    .await?;
    Ok(Json(result))
}
