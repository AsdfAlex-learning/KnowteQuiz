//! Web-mode server: startup, shared state and the route table.
//!
//! Handlers live in sibling modules grouped by feature (mirroring
//! `src/commands/`); this file only wires them together.

mod data;
mod documents;
mod exploration;
mod llm_runs;
mod media;
mod mistakes;
mod notes;
mod quiz;
mod security;
mod settings;

#[cfg(test)]
mod tests;

use axum::extract::DefaultBodyLimit;
use axum::handler::Handler;
use axum::routing::{delete, get, post};
use axum::Router;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tower_http::services::{ServeDir, ServeFile};

use crate::errors::AppError;
use crate::models::diagnosis::DiagnosisSession;
use crate::services::exploration::session_store as exploration_store;
use crate::services::{config, diagnosis_session_service, storage};

pub struct AppState {
    pub data_dir: PathBuf,
    pub diagnosis_sessions: Mutex<HashMap<String, DiagnosisSession>>,
}

fn get_dist_dir() -> PathBuf {
    let mut candidates = vec![PathBuf::from("../dist")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            candidates.push(exe_dir.join("../../../dist"));
            candidates.push(exe_dir.join("../../dist"));
            candidates.push(exe_dir.join("../Resources/dist"));
            candidates.push(exe_dir.join("Resources/dist"));
            candidates.push(exe_dir.join("dist"));
        }
    }
    for candidate in &candidates {
        if candidate.exists() {
            return candidate.clone();
        }
    }
    PathBuf::from("../dist")
}

pub async fn start(
    port: u16,
    data_dir_override: Option<PathBuf>,
    lan: bool,
) -> Result<(), AppError> {
    // An explicit --data-dir (used by hermetic smoke tests) skips the legacy
    // migration: it is a scratch dir, not a user profile.
    let data_dir = match data_dir_override {
        Some(dir) => dir,
        None => {
            let data_dir = storage::default_app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;

            // Web mode used to store data in `<data_dir>/knowtequiz`, separate
            // from the desktop app data dir. Copy missing files over so old
            // web data survives.
            if let Some(legacy_dir) = dirs::data_dir().map(|base| base.join("knowtequiz")) {
                let migrated = storage::migrate_legacy_web_data(&legacy_dir, &data_dir)?;
                if migrated > 0 {
                    println!(
                        "Migrated {} web data file(s) into {}",
                        migrated,
                        data_dir.display()
                    );
                }
            }
            data_dir
        }
    };
    std::fs::create_dir_all(&data_dir)?;

    // Remove diagnosis sessions left over from previous runs.
    let cleanup_dir = data_dir.clone();
    tokio::task::spawn_blocking(move || {
        let _ = diagnosis_session_service::cleanup_expired_sessions(&cleanup_dir, 7);
        let _ = exploration_store::cleanup_expired_sessions(&cleanup_dir, 7);
    });

    let app_state = Arc::new(AppState {
        data_dir,
        diagnosis_sessions: Mutex::new(HashMap::new()),
    });

    let app = build_router_with_lan(app_state, &get_dist_dir(), lan);

    let bind_addr = if lan {
        security::lan_listener_addr(port)
    } else {
        security::listener_addr(port)
    };
    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to bind TCP listener: {}", e)))?;

    println!("KnowteQuiz web server running on http://localhost:{}", port);
    if lan {
        for ip in lan_ipv4_addresses() {
            println!("  LAN: http://{}:{}", ip, port);
        }
        println!(
            "  LAN access enabled (--lan): the API has no authentication. Anyone on this \
             network can read your notes, change settings and use your configured LLM. \
             Use only on a trusted network."
        );
    }

    axum::serve(listener, app)
        .await
        .map_err(|e| AppError::Internal(format!("Server error: {}", e)))?;

    Ok(())
}

/// Best-effort LAN IPv4 addresses for the startup banner. On Unix the
/// interface list comes from `ifconfig` (multiple interfaces / VPNs); Windows
/// and other platforms fall back to a UDP `connect` probe (sends no packets,
/// just asks the OS which local address would be routed out). Only private
/// addresses are reported: they are the ones the `--lan` Host policy accepts.
fn lan_ipv4_addresses() -> Vec<std::net::Ipv4Addr> {
    let mut ips: Vec<std::net::Ipv4Addr> = Vec::new();

    #[cfg(unix)]
    if let Ok(output) = std::process::Command::new("ifconfig").output() {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let Some(rest) = line.trim().strip_prefix("inet ") else {
                continue;
            };
            let Some(ip) = rest
                .split_whitespace()
                .next()
                .and_then(|raw| raw.parse::<std::net::Ipv4Addr>().ok())
            else {
                continue;
            };
            if ip.is_private() && !ips.contains(&ip) {
                ips.push(ip);
            }
        }
    }

    if ips.is_empty() {
        if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if socket.connect("8.8.8.8:80").is_ok() {
                if let Ok(addr) = socket.local_addr() {
                    if let std::net::IpAddr::V4(ip) = addr.ip() {
                        if ip.is_private() {
                            ips.push(ip);
                        }
                    }
                }
            }
        }
    }
    ips
}

/// Single source of truth for the route table. Tests build this directly so
/// the production path patterns are covered. Route params use axum 0.7 `:param`
/// syntax — `{param}` is axum 0.8 syntax and never matches here.
#[cfg(test)]
fn build_router(state: Arc<AppState>, dist_dir: &Path) -> Router {
    build_router_with_lan(state, dist_dir, false)
}

fn build_router_with_lan(state: Arc<AppState>, dist_dir: &Path, lan: bool) -> Router {
    let index_path = dist_dir.join("index.html");
    let serve_dir = ServeDir::new(dist_dir).fallback(ServeFile::new(index_path));

    // CORS is baked in at construction time; changes need a server restart.
    let extra_origins = config::get_settings_path(&state.data_dir)
        .map(|settings| settings.cors.allow_origins)
        .unwrap_or_default();

    Router::new()
        .route("/api/notes/scan", get(notes::scan_notes_handler))
        .route("/api/fs/dirs", get(notes::list_directories_handler))
        .route("/api/notes/read", get(notes::read_note_handler))
        .route("/api/notes/asset", get(notes::read_note_asset_handler))
        .route(
            "/api/settings",
            get(settings::get_settings_handler).post(settings::save_settings_handler),
        )
        .route(
            "/api/test-connection",
            post(settings::test_connection_handler),
        )
        .route("/api/probe-llm", post(settings::probe_llm_handler))
        .route("/api/llm/models", post(settings::list_models_handler))
        .route("/api/llm/runs", get(llm_runs::llm_list_runs_handler))
        .route(
            "/api/documents/convert",
            post(documents::convert_document_handler),
        )
        .route(
            "/api/documents/status",
            get(documents::document_status_handler),
        )
        .route(
            "/api/exploration/sessions",
            get(exploration::exploration_list_handler)
                .post(exploration::exploration_create_handler),
        )
        .route(
            "/api/exploration/sessions/:id",
            get(exploration::exploration_get_handler)
                .delete(exploration::exploration_delete_handler),
        )
        .route(
            "/api/exploration/sessions/:id/start",
            post(exploration::exploration_start_handler),
        )
        .route(
            "/api/exploration/sessions/:id/domains",
            post(exploration::exploration_confirm_domains_handler),
        )
        .route(
            "/api/exploration/sessions/:id/question",
            post(exploration::exploration_next_question_handler),
        )
        .route(
            "/api/exploration/sessions/:id/ask",
            post(exploration::exploration_ask_handler),
        )
        .route(
            "/api/exploration/sessions/:id/undo",
            post(exploration::exploration_undo_handler),
        )
        .route(
            "/api/exploration/sessions/:id/redo",
            post(exploration::exploration_redo_handler),
        )
        .route(
            "/api/exploration/sessions/:id/finish",
            post(exploration::exploration_finish_handler),
        )
        .route(
            "/api/exploration/sessions/:id/skip",
            post(exploration::exploration_skip_handler),
        )
        .route(
            "/api/exploration/sessions/:id/btw",
            post(exploration::exploration_aside_handler),
        )
        .route(
            "/api/exploration/sessions/:id/export",
            post(exploration::exploration_export_handler),
        )
        .route(
            "/api/exploration/sessions/:id/save",
            post(exploration::exploration_save_to_vault_handler),
        )
        .route(
            "/api/exploration/sessions/:id/continue",
            post(exploration::exploration_continue_handler),
        )
        .route(
            "/api/exploration/import",
            post(exploration::exploration_import_handler),
        )
        .route("/api/llm/runs/:id", get(llm_runs::llm_get_run_handler))
        .route(
            "/api/llm/runs/:id/prompt",
            get(llm_runs::llm_run_prompt_handler),
        )
        .route(
            "/api/llm/runs/:id/response",
            get(llm_runs::llm_run_response_handler),
        )
        .route("/api/data/backup", post(data::backup_data_handler))
        .route("/api/data/status", get(data::data_status_handler))
        .route(
            "/api/data/restore-latest",
            post(data::restore_latest_backup_handler),
        )
        .route(
            "/api/data/media",
            get(media::get_media_handler)
                .post(media::save_media_handler.layer(DefaultBodyLimit::max(52 * 1024 * 1024))),
        )
        .route(
            "/api/prompt-templates",
            get(data::list_prompt_templates_handler).post(data::save_prompt_template_handler),
        )
        .route(
            "/api/prompt-templates/:name",
            delete(data::delete_prompt_template_handler),
        )
        .route(
            "/api/mistakes",
            get(mistakes::load_mistakes_handler).post(mistakes::save_mistake_handler),
        )
        .route(
            "/api/mistakes/review",
            post(mistakes::mark_mistake_reviewed_handler),
        )
        .route("/api/quiz/generate", post(quiz::generate_quiz_handler))
        .route(
            "/api/quiz/knowledge-points",
            post(quiz::extract_knowledge_points_handler),
        )
        .route("/api/quiz/diagnose", post(quiz::submit_diagnosis_handler))
        .route(
            "/api/quiz/diagnose/:session_id/follow_up",
            post(quiz::diagnose_follow_up_handler),
        )
        .route(
            "/api/quiz/diagnose/:session_id/report",
            get(quiz::report_handler).post(quiz::generate_report_handler),
        )
        .route(
            "/api/sessions/cleanup",
            post(quiz::cleanup_sessions_handler),
        )
        .fallback_service(serve_dir)
        .layer(security::local_cors_layer(&extra_origins))
        .layer(axum::middleware::from_fn(security::security_headers_guard))
        .layer(axum::middleware::from_fn_with_state(
            Arc::new(security::SecurityMode { lan }),
            security::origin_guard,
        ))
        .layer(axum::middleware::from_fn_with_state(
            Arc::new(security::SecurityMode { lan }),
            security::host_guard,
        ))
        .with_state(state)
}
