use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Json, Path as AxumPath, Query, State},
    handler::Handler,
    http::{header, HeaderMap, HeaderValue, Method, Request},
    response::{
        sse::{Event, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;
use tokio_stream::wrappers::UnboundedReceiverStream;
use tokio_stream::StreamExt;
use tower::util::ServiceExt;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};

use crate::errors::AppError;
use crate::models::diagnosis::{DiagnosisReport, DiagnosisSession};
use crate::models::exploration::{
    AsideExplorationRequest, AskExplorationRequest, ConfirmExplorationDomainsRequest,
    CreateExplorationSessionRequest, ExplorationSession, ExplorationSessionSummary,
    ImportExplorationRequest, SaveExplorationToVaultRequest,
};
use crate::models::mistake::{MistakeEntry, MistakeFilter};
use crate::models::note::{DirectoryListing, NoteContent, NoteTreeNode};
use crate::models::quiz::QuizStreamParams;
use crate::models::settings::{LlmConfig, Settings};
use crate::services::exploration::engine::{self as exploration_engine, ExplorationStreamEvent};
use crate::services::exploration::export::{self as exploration_export, ExportResult};
use crate::services::exploration::session_store as exploration_store;
use crate::services::llm_service::ConnectionTestResult;
use crate::services::{
    config, diagnosis_session_service, doc_parser, fs_service, llm_run_store, llm_service,
    media_service, mistake_service, note_service, quiz_engine, storage,
};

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

fn listener_addr(port: u16) -> String {
    format!("127.0.0.1:{}", port)
}

/// Reject DNS-rebinding requests before they reach any API handler.
/// Browsers always send `Host`; a missing header is allowed for local CLI and
/// in-process tests. IPv6 hosts are expected in bracketed form.
fn host_is_allowed(host: Option<&str>) -> bool {
    let Some(raw) = host else {
        return true;
    };
    if raw == "::1" {
        return true;
    }
    let hostname = if let Some(rest) = raw.strip_prefix('[') {
        rest.split_once(']').map(|(name, _)| name).unwrap_or(rest)
    } else {
        raw.rsplit_once(':').map(|(name, _)| name).unwrap_or(raw)
    };
    matches!(hostname, "127.0.0.1" | "localhost" | "::1")
}

async fn host_guard(request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    if !host_is_allowed(host) {
        return (
            axum::http::StatusCode::FORBIDDEN,
            "Forbidden: unexpected Host header",
        )
            .into_response();
    }
    next.run(request).await
}

/// Only these methods can mutate data. GET/HEAD/OPTIONS are left alone so the
/// read-only APIs (and browser preflight) keep working.
fn is_state_changing(method: &Method) -> bool {
    method == Method::POST
        || method == Method::PUT
        || method == Method::PATCH
        || method == Method::DELETE
}

/// Extract the host component of an `Origin` header without pulling in a URL
/// parser. Handles `http://127.0.0.1:14200`, `https://localhost`, and
/// `http://[::1]:14200`.
fn origin_host(origin: &str) -> Option<&str> {
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))?;
    let authority = rest.split('/').next()?;
    if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next()
    } else {
        Some(authority.split(':').next().unwrap_or(authority))
    }
}

fn origin_is_loopback(origin: &str) -> bool {
    matches!(origin_host(origin), Some("127.0.0.1" | "localhost" | "::1"))
}

/// Browser-origin guard for state-changing requests.
///
/// The Host guard stops DNS rebinding, but it cannot stop a page served from
/// another origin from sending a simple (no-preflight) POST to loopback. CORS
/// only controls whether the response is readable; it does not stop the write.
/// State-changing requests must therefore come from a loopback origin (the app
/// itself or the Vite dev server) or from a non-browser client that omits
/// `Origin` (curl, local CLI, tests). Configured external origins are read-only
/// by design and are rejected for mutations.
async fn origin_guard(request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    if is_state_changing(request.method()) {
        let cross_site = request
            .headers()
            .get("sec-fetch-site")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.eq_ignore_ascii_case("cross-site"));
        if cross_site {
            return (
                axum::http::StatusCode::FORBIDDEN,
                "Forbidden: cross-site request",
            )
                .into_response();
        }

        if let Some(origin) = request
            .headers()
            .get(header::ORIGIN)
            .and_then(|value| value.to_str().ok())
        {
            if !origin_is_loopback(origin) {
                return (
                    axum::http::StatusCode::FORBIDDEN,
                    "Forbidden: unexpected Origin header",
                )
                    .into_response();
            }
        }
    }
    next.run(request).await
}

/// Security headers for the web-mode SPA and its API responses.
///
/// Tauri's CSP only applies to the desktop webview; the Axum server needs its
/// own headers. A route that already set a CSP (the sandboxed SVG asset route)
/// keeps its stricter value.
async fn security_headers_guard(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    let x_frame_options = axum::http::HeaderName::from_static("x-frame-options");
    headers
        .entry(x_frame_options)
        .or_insert(HeaderValue::from_static("DENY"));

    let nosniff = axum::http::HeaderName::from_static("x-content-type-options");
    headers
        .entry(nosniff)
        .or_insert(HeaderValue::from_static("nosniff"));

    let referrer = axum::http::HeaderName::from_static("referrer-policy");
    headers
        .entry(referrer)
        .or_insert(HeaderValue::from_static("no-referrer"));

    let csp = axum::http::HeaderName::from_static("content-security-policy");
    if !headers.contains_key(&csp) {
        headers.insert(
            csp,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
                 img-src 'self' data: asset: http://asset.localhost; \
                 media-src 'self' data: asset: http://asset.localhost; \
                 font-src 'self' data:; connect-src 'self'; \
                 frame-ancestors 'none'; base-uri 'none'; object-src 'none'; \
                 form-action 'self'",
            ),
        );
    }

    response
}

fn allowed_cors_origins() -> Vec<HeaderValue> {
    vec![
        HeaderValue::from_static("http://localhost:1420"),
        HeaderValue::from_static("http://127.0.0.1:1420"),
    ]
}

/// Combine the built-in dev origins with any user-configured extras.
/// Empty or malformed origin strings are ignored (they are user-entered).
fn cors_origins(extra_origins: &[String]) -> Vec<HeaderValue> {
    let mut origins = allowed_cors_origins();
    for origin in extra_origins {
        let trimmed = origin.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(value) = HeaderValue::from_str(trimmed) {
            origins.push(value);
        }
    }
    origins
}

/// Build the CORS layer. Beyond the built-in dev origins, any origin listed in
/// `settings.cors.allow_origins` is permitted so external browser tools and
/// custom pages can consume the LLM-run API.
///
/// The layer is built once when the router is constructed, so changes to the
/// allow-list require a web-server restart.
fn local_cors_layer(extra_origins: &[String]) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(cors_origins(extra_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::CONTENT_TYPE])
}

fn send_missing_session_error(
    tx: &UnboundedSender<quiz_engine::DiagnosisStreamEvent>,
    session_id: &str,
) {
    let _ = tx.send(quiz_engine::DiagnosisStreamEvent::Error {
        message: format!("Session {} not found", session_id),
    });
}

// ── Session management (delegated to shared service) ────────────────────────

fn load_diagnosis_session(
    state: &AppState,
    session_id: &str,
) -> Result<DiagnosisSession, AppError> {
    diagnosis_session_service::load_from_cache_or_disk(
        &state.diagnosis_sessions,
        &state.data_dir,
        session_id,
    )
}

fn cache_diagnosis_session(state: &AppState, session: DiagnosisSession) -> Result<(), AppError> {
    diagnosis_session_service::cache_session(&state.diagnosis_sessions, &state.data_dir, session)
}

fn discard_diagnosis_session(state: &AppState, session_id: &str) -> Result<(), AppError> {
    diagnosis_session_service::discard_session(
        &state.diagnosis_sessions,
        &state.data_dir,
        session_id,
    )
}

fn finish_diagnosis_session(state: &AppState, session: DiagnosisSession) -> Result<(), AppError> {
    diagnosis_session_service::finish_session(&state.diagnosis_sessions, &state.data_dir, session)
}

pub async fn start(port: u16, data_dir_override: Option<PathBuf>) -> Result<(), AppError> {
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

    let app = build_router(app_state, &get_dist_dir());

    let listener = tokio::net::TcpListener::bind(listener_addr(port))
        .await
        .map_err(|e| AppError::Internal(format!("Failed to bind TCP listener: {}", e)))?;

    println!("KnowteQuiz web server running on http://localhost:{}", port);

    axum::serve(listener, app)
        .await
        .map_err(|e| AppError::Internal(format!("Server error: {}", e)))?;

    Ok(())
}

/// Single source of truth for the route table. Tests build this directly so
/// the production path patterns are covered. Route params use axum 0.7 `:param`
/// syntax — `{param}` is axum 0.8 syntax and never matches here.
fn build_router(state: Arc<AppState>, dist_dir: &Path) -> Router {
    let index_path = dist_dir.join("index.html");
    let serve_dir = ServeDir::new(dist_dir).fallback(ServeFile::new(index_path));

    // CORS is baked in at construction time; changes need a server restart.
    let extra_origins = config::get_settings_path(&state.data_dir)
        .map(|settings| settings.cors.allow_origins)
        .unwrap_or_default();

    Router::new()
        .route("/api/notes/scan", get(scan_notes_handler))
        .route("/api/fs/dirs", get(list_directories_handler))
        .route("/api/notes/read", get(read_note_handler))
        .route("/api/notes/asset", get(read_note_asset_handler))
        .route(
            "/api/settings",
            get(get_settings_handler).post(save_settings_handler),
        )
        .route("/api/test-connection", post(test_connection_handler))
        .route("/api/probe-llm", post(probe_llm_handler))
        .route("/api/llm/models", post(list_models_handler))
        .route("/api/llm/runs", get(llm_list_runs_handler))
        .route("/api/documents/convert", post(convert_document_handler))
        .route("/api/documents/status", get(document_status_handler))
        .route(
            "/api/exploration/sessions",
            get(exploration_list_handler).post(exploration_create_handler),
        )
        .route(
            "/api/exploration/sessions/:id",
            get(exploration_get_handler).delete(exploration_delete_handler),
        )
        .route(
            "/api/exploration/sessions/:id/start",
            post(exploration_start_handler),
        )
        .route(
            "/api/exploration/sessions/:id/domains",
            post(exploration_confirm_domains_handler),
        )
        .route(
            "/api/exploration/sessions/:id/question",
            post(exploration_next_question_handler),
        )
        .route(
            "/api/exploration/sessions/:id/ask",
            post(exploration_ask_handler),
        )
        .route(
            "/api/exploration/sessions/:id/undo",
            post(exploration_undo_handler),
        )
        .route(
            "/api/exploration/sessions/:id/redo",
            post(exploration_redo_handler),
        )
        .route(
            "/api/exploration/sessions/:id/finish",
            post(exploration_finish_handler),
        )
        .route(
            "/api/exploration/sessions/:id/skip",
            post(exploration_skip_handler),
        )
        .route(
            "/api/exploration/sessions/:id/btw",
            post(exploration_aside_handler),
        )
        .route(
            "/api/exploration/sessions/:id/export",
            post(exploration_export_handler),
        )
        .route(
            "/api/exploration/sessions/:id/save",
            post(exploration_save_to_vault_handler),
        )
        .route(
            "/api/exploration/sessions/:id/continue",
            post(exploration_continue_handler),
        )
        .route("/api/exploration/import", post(exploration_import_handler))
        .route("/api/llm/runs/:id", get(llm_get_run_handler))
        .route("/api/llm/runs/:id/prompt", get(llm_run_prompt_handler))
        .route("/api/llm/runs/:id/response", get(llm_run_response_handler))
        .route("/api/data/backup", post(backup_data_handler))
        .route("/api/data/status", get(data_status_handler))
        .route(
            "/api/data/restore-latest",
            post(restore_latest_backup_handler),
        )
        .route(
            "/api/data/media",
            get(get_media_handler)
                .post(save_media_handler.layer(DefaultBodyLimit::max(52 * 1024 * 1024))),
        )
        .route("/api/prompt-templates", get(list_prompt_templates_handler))
        .route(
            "/api/mistakes",
            get(load_mistakes_handler).post(save_mistake_handler),
        )
        .route("/api/mistakes/review", post(mark_mistake_reviewed_handler))
        .route("/api/quiz/generate", post(generate_quiz_handler))
        .route("/api/quiz/diagnose", post(submit_diagnosis_handler))
        .route(
            "/api/quiz/diagnose/:session_id/follow_up",
            post(diagnose_follow_up_handler),
        )
        .route(
            "/api/quiz/diagnose/:session_id/report",
            get(report_handler).post(generate_report_handler),
        )
        .route("/api/sessions/cleanup", post(cleanup_sessions_handler))
        .fallback_service(serve_dir)
        .layer(local_cors_layer(&extra_origins))
        .layer(axum::middleware::from_fn(security_headers_guard))
        .layer(axum::middleware::from_fn(origin_guard))
        .layer(axum::middleware::from_fn(host_guard))
        .with_state(state)
}

#[derive(Deserialize)]
struct ScanNotesQuery {
    root_path: String,
}

#[derive(Deserialize)]
struct ListDirectoriesQuery {
    #[serde(default)]
    path: Option<String>,
}

async fn list_directories_handler(
    Query(query): Query<ListDirectoriesQuery>,
) -> Result<Json<DirectoryListing>, AppError> {
    let listing =
        tokio::task::spawn_blocking(move || fs_service::list_directories(query.path.as_deref()))
            .await
            .map_err(|e| AppError::Internal(format!("Directory listing task failed: {e}")))??;
    Ok(Json(listing))
}

async fn scan_notes_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ScanNotesQuery>,
) -> Result<Json<Vec<NoteTreeNode>>, AppError> {
    let result = fs_service::scan_directory_with_index(&query.root_path, &state.data_dir).await?;
    Ok(Json(result))
}

#[derive(Deserialize)]
struct ReadNoteQuery {
    path: String,
}

#[derive(Deserialize)]
struct ReadNoteAssetQuery {
    path: String,
}

async fn read_note_handler(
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

async fn read_note_asset_handler(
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

fn asset_content_type(path: &Path) -> Option<&'static str> {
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

async fn get_settings_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, AppError> {
    let data_dir = state.data_dir.clone();
    let settings = tokio::task::spawn_blocking(move || config::get_settings_path(&data_dir))
        .await
        .map_err(|e| AppError::Internal(format!("Get settings task failed: {e}")))??;
    let has_api_key = !settings.llm.api_key.trim().is_empty();
    let mut value = serde_json::to_value(&settings)
        .map_err(|e| AppError::Internal(format!("Serialize settings: {e}")))?;
    value["llm"]["api_key"] = serde_json::Value::String(String::new());
    value["llm"]["has_api_key"] = serde_json::Value::Bool(has_api_key);
    Ok(Json(value))
}

async fn save_settings_handler(
    State(state): State<Arc<AppState>>,
    Json(settings): Json<Settings>,
) -> Result<Json<bool>, AppError> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || {
        let mut incoming = settings;
        incoming.llm = fill_missing_api_key(&data_dir, incoming.llm)?;
        config::save_settings_path(&data_dir, &incoming)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Save settings task failed: {e}")))??;
    Ok(Json(true))
}

fn fill_missing_api_key(data_dir: &Path, mut llm: LlmConfig) -> Result<LlmConfig, AppError> {
    if llm.api_key.trim().is_empty() {
        let saved = config::get_settings_path(data_dir)?.llm;
        let same_endpoint = if saved.base_url.trim().is_empty() && llm.base_url.trim().is_empty() {
            true
        } else {
            match (
                llm_service::normalize_base_url(&saved.base_url),
                llm_service::normalize_base_url(&llm.base_url),
            ) {
                (Ok(saved_url), Ok(pending_url)) => saved_url == pending_url,
                _ => false,
            }
        };
        if same_endpoint {
            llm.api_key = saved.api_key;
        }
    }
    Ok(llm)
}

#[derive(Deserialize)]
struct TestConnectionBody {
    llm: Option<LlmConfig>,
}

async fn test_connection_handler(
    State(state): State<Arc<AppState>>,
    body: Option<Json<TestConnectionBody>>,
) -> Result<Json<ConnectionTestResult>, AppError> {
    // A request body carrying `llm` probes an edited-but-unsaved config;
    // an empty body keeps probing the saved settings.
    let llm = match body {
        Some(Json(TestConnectionBody { llm: Some(pending) })) => {
            fill_missing_api_key(&state.data_dir, pending)?
        }
        _ => config::get_settings_path(&state.data_dir)?.llm,
    };
    Ok(Json(llm_service::test_connection(&llm).await?))
}

#[derive(Deserialize)]
struct ListModelsRequest {
    #[serde(default)]
    llm: Option<LlmConfig>,
}

async fn list_models_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ListModelsRequest>,
) -> Result<Json<Vec<String>>, AppError> {
    let effective = match request.llm {
        Some(pending) => fill_missing_api_key(&state.data_dir, pending)?,
        None => config::get_settings_path(&state.data_dir)?.llm,
    };
    Ok(Json(llm_service::list_models(&effective).await?))
}

async fn probe_llm_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<llm_service::LlmCapabilities>, AppError> {
    let settings = config::get_settings_path(&state.data_dir)?;
    let capabilities = llm_service::probe_capabilities(&settings.llm).await?;
    // Persist the probed capability so call_llm can trust it on later runs.
    let mut updated = settings;
    updated.llm.supports_response_format = Some(capabilities.supports_response_format);
    config::save_settings_path(&state.data_dir, &updated)?;
    Ok(Json(capabilities))
}

#[derive(Deserialize)]
struct LlmRunListQuery {
    limit: Option<usize>,
    kind: Option<String>,
}

/// List recorded LLM runs (newest first). Metadata only — never the prompt or
/// the raw response, so this stays cheap to poll.
#[derive(Deserialize)]
struct ConvertDocumentBody {
    source_path: String,
}

#[derive(Deserialize)]
struct DocumentStatusQuery {
    path: String,
}

/// Convert a document into a Markdown note next to its source.
async fn convert_document_handler(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ConvertDocumentBody>,
) -> Result<Json<crate::models::doc_parse::ConvertOutcome>, AppError> {
    let resolved =
        crate::services::fs_service::resolve_note_path(&state.data_dir, &body.source_path).await?;
    let outcome = doc_parser::convert_document(&resolved.to_string_lossy()).await?;
    Ok(Json(outcome))
}

/// Whether a document has a converted note, and whether that note is stale.
async fn document_status_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DocumentStatusQuery>,
) -> Result<Json<crate::models::doc_parse::DocumentStatus>, AppError> {
    let resolved =
        crate::services::fs_service::resolve_note_path(&state.data_dir, &query.path).await?;
    Ok(Json(doc_parser::document_status(&resolved)))
}

// ── Exploration sessions ────────────────────────────────────────────────────

async fn exploration_create_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateExplorationSessionRequest>,
) -> Result<Json<ExplorationSession>, AppError> {
    let data_dir = state.data_dir.clone();
    let session = tokio::task::spawn_blocking(move || {
        exploration_store::create_session(
            &data_dir,
            request.source_paths,
            request.title,
            request.baseline,
        )
    })
    .await
    .map_err(|e| AppError::Internal(format!("Exploration create task failed: {e}")))??;
    Ok(Json(session))
}

async fn exploration_list_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<ExplorationSessionSummary>>, AppError> {
    let data_dir = state.data_dir.clone();
    let rows = tokio::task::spawn_blocking(move || exploration_store::list_sessions(&data_dir))
        .await
        .map_err(|e| AppError::Internal(format!("Exploration list task failed: {e}")))??;
    Ok(Json(rows))
}

async fn exploration_get_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    let data_dir = state.data_dir.clone();
    let session = tokio::task::spawn_blocking(move || {
        exploration_store::load_session(&data_dir, &session_id)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Exploration load task failed: {e}")))??;
    Ok(Json(session))
}

async fn exploration_delete_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<bool>, AppError> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || exploration_store::delete_session(&data_dir, &session_id))
        .await
        .map_err(|e| AppError::Internal(format!("Exploration delete task failed: {e}")))??;
    Ok(Json(true))
}

async fn exploration_next_question_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session = exploration_engine::next_question(&state.data_dir, &session_id).await?;
    Ok(Json(session))
}

async fn exploration_ask_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
    Json(request): Json<AskExplorationRequest>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session =
        exploration_engine::ask_turn(&state.data_dir, &session_id, &request.answer).await?;
    Ok(Json(session))
}

async fn exploration_undo_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    Ok(Json(exploration_engine::undo(
        &state.data_dir,
        &session_id,
    )?))
}

async fn exploration_redo_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    Ok(Json(exploration_engine::redo(
        &state.data_dir,
        &session_id,
    )?))
}

async fn exploration_finish_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    Ok(Json(exploration_engine::finish_early(
        &state.data_dir,
        &session_id,
    )?))
}

async fn exploration_skip_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session = exploration_engine::skip_concept(&state.data_dir, &session_id).await?;
    Ok(Json(session))
}

async fn exploration_aside_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
    Json(request): Json<AsideExplorationRequest>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session =
        exploration_engine::ask_aside(&state.data_dir, &session_id, &request.question).await?;
    Ok(Json(session))
}

async fn exploration_export_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExportResult>, AppError> {
    let session = exploration_store::load_session(&state.data_dir, &session_id)?;
    Ok(Json(exploration_export::export_session(
        &state.data_dir,
        &session,
    )?))
}

async fn exploration_save_to_vault_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
    Json(request): Json<SaveExplorationToVaultRequest>,
) -> Result<Json<String>, AppError> {
    let session = exploration_store::load_session(&state.data_dir, &session_id)?;
    let path = exploration_export::save_to_vault(&state.data_dir, &session, &request.file_name)?;
    Ok(Json(path))
}

async fn exploration_import_handler(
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

async fn exploration_continue_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<ExplorationSession>, AppError> {
    let session = exploration_export::continue_session(&state.data_dir, &session_id).await?;
    Ok(Json(session))
}

async fn exploration_start_handler(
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

async fn exploration_confirm_domains_handler(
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

async fn llm_list_runs_handler(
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
async fn llm_get_run_handler(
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
async fn llm_run_prompt_handler(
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
async fn llm_run_response_handler(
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

async fn backup_data_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<storage::DataBackupResult>, AppError> {
    let data_dir = state.data_dir.clone();
    let result = tokio::task::spawn_blocking(move || storage::backup_data_files_path(&data_dir))
        .await
        .map_err(|e| AppError::Internal(format!("Backup task failed: {e}")))??;
    Ok(Json(result))
}

async fn data_status_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<storage::DataStatus>, AppError> {
    let data_dir = state.data_dir.clone();
    let result = tokio::task::spawn_blocking(move || storage::data_status_path(&data_dir))
        .await
        .map_err(|e| AppError::Internal(format!("Data status task failed: {e}")))??;
    Ok(Json(result))
}

async fn restore_latest_backup_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<storage::DataRestoreResult>, AppError> {
    let data_dir = state.data_dir.clone();
    let result =
        tokio::task::spawn_blocking(move || storage::restore_latest_backup_path(&data_dir))
            .await
            .map_err(|e| AppError::Internal(format!("Restore task failed: {e}")))??;
    if let Ok(mut sessions) = state.diagnosis_sessions.lock() {
        sessions.clear();
    }
    Ok(Json(result))
}

async fn list_prompt_templates_handler() -> Result<Json<Vec<(String, String, String)>>, AppError> {
    Ok(Json(crate::utils::prompt_templates::list_template_sets()))
}

async fn load_mistakes_handler(
    State(state): State<Arc<AppState>>,
    Query(filter): Query<MistakeFilter>,
) -> Result<Json<Vec<MistakeEntry>>, AppError> {
    let data_dir = state.data_dir.clone();
    let mistakes =
        tokio::task::spawn_blocking(move || mistake_service::load_mistakes(&data_dir, &filter))
            .await
            .map_err(|e| AppError::Internal(format!("Load mistakes task failed: {e}")))??;
    Ok(Json(mistakes))
}

async fn save_mistake_handler(
    State(state): State<Arc<AppState>>,
    Json(entry): Json<MistakeEntry>,
) -> Result<Json<MistakeEntry>, AppError> {
    let data_dir = state.data_dir.clone();
    let saved =
        tokio::task::spawn_blocking(move || mistake_service::save_mistake(&data_dir, entry))
            .await
            .map_err(|e| AppError::Internal(format!("Save mistake task failed: {e}")))??;
    Ok(Json(saved))
}

#[derive(Deserialize)]
struct MarkMistakeReviewRequest {
    mistake_id: String,
    quality: u32,
}

async fn mark_mistake_reviewed_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<MarkMistakeReviewRequest>,
) -> Result<Json<bool>, AppError> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || {
        mistake_service::mark_mistake_reviewed(&data_dir, &request.mistake_id, request.quality)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Mark mistake reviewed task failed: {e}")))??;
    Ok(Json(true))
}

async fn generate_quiz_handler(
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

async fn submit_diagnosis_handler(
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

async fn diagnose_follow_up_handler(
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

async fn report_handler(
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

async fn generate_report_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(session_id): AxumPath<String>,
) -> Result<Json<DiagnosisReport>, AppError> {
    let _turn_guard = diagnosis_session_service::begin_session_turn(&state.data_dir, &session_id)?;
    let mut session = load_diagnosis_session(&state, &session_id)
        .map_err(|_| AppError::NotFound(format!("Session {} not found", session_id)))?;

    if let Some(ref report) = session.final_report {
        finish_diagnosis_session(&state, session.clone())?;
        Ok(Json(report.clone()))
    } else {
        let report = quiz_engine::generate_diagnosis_report(&state.data_dir, &session).await?;
        session.final_report = Some(report.clone());
        finish_diagnosis_session(&state, session)?;
        Ok(Json(report))
    }
}

async fn cleanup_sessions_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<diagnosis_session_service::SessionCleanupResult>, AppError> {
    let data_dir = state.data_dir.clone();
    let result = tokio::task::spawn_blocking(move || {
        diagnosis_session_service::cleanup_expired_sessions(&data_dir, 7)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Session cleanup task failed: {e}")))??;
    Ok(Json(result))
}

#[derive(Deserialize)]
struct SaveMediaQuery {
    kind: String,
    file_name: String,
}

async fn save_media_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SaveMediaQuery>,
    body: Bytes,
) -> Result<Json<media_service::MediaSaved>, AppError> {
    let data_dir = state.data_dir.clone();
    let saved = tokio::task::spawn_blocking(move || {
        media_service::save_media_file(&data_dir, &query.kind, &query.file_name, &body)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Media save task failed: {e}")))??;
    Ok(Json(saved))
}

#[derive(Deserialize)]
struct GetMediaQuery {
    name: String,
}

async fn get_media_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<GetMediaQuery>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let data_dir = state.data_dir.clone();
    let name = query.name.clone();
    let path =
        tokio::task::spawn_blocking(move || media_service::media_path_by_name(&data_dir, &name))
            .await
            .map_err(|e| AppError::Internal(format!("Media lookup task failed: {e}")))??;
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

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use tower::util::ServiceExt;

    #[test]
    fn default_listener_addr_uses_loopback_only() {
        assert_eq!(listener_addr(14200), "127.0.0.1:14200");
    }

    #[test]
    fn cors_allows_only_local_dev_origins() {
        let origins = allowed_cors_origins();

        assert_eq!(origins.len(), 2);
        assert!(origins.contains(&HeaderValue::from_static("http://localhost:1420")));
        assert!(origins.contains(&HeaderValue::from_static("http://127.0.0.1:1420")));
    }

    #[test]
    fn cors_layer_adds_configured_origins_and_ignores_malformed_ones() {
        let origins = cors_origins(&[
            "http://localhost:3000".to_string(),
            "   ".to_string(),
            String::new(),
        ]);

        assert_eq!(origins.len(), 3, "two dev origins plus one valid extra");
        assert!(origins.contains(&HeaderValue::from_static("http://localhost:3000")));
        // Blank entries must not produce empty headers.
        assert!(origins.iter().all(|value| !value.is_empty()));
    }

    #[test]
    fn missing_diagnosis_session_sends_error_event() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        send_missing_session_error(&tx, "missing-session");

        match rx.try_recv().expect("an error event should be sent") {
            quiz_engine::DiagnosisStreamEvent::Error { message } => {
                assert!(message.contains("missing-session"));
            }
            other => panic!("expected error event, got {:?}", event_name(&other)),
        }
    }

    #[test]
    fn load_diagnosis_session_falls_back_to_persisted_session() {
        let data_dir = temp_data_dir("load_diagnosis_session_falls_back_to_persisted_session");
        let session = diagnosis_session("session-from-disk");
        diagnosis_session_service::save_session(&data_dir, &session)
            .expect("session should be persisted");
        let state = AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        };

        let loaded = load_diagnosis_session(&state, "session-from-disk")
            .expect("session should load from disk");

        assert_eq!(loaded.session_id, "session-from-disk");
        assert_eq!(loaded.question, "What is ownership?");
    }

    #[test]
    fn discard_diagnosis_session_removes_memory_and_disk_state() {
        let data_dir = temp_data_dir("discard_diagnosis_session_removes_memory_and_disk_state");
        let session = diagnosis_session("discard-me");
        let state = AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        };
        cache_diagnosis_session(&state, session).expect("session should be cached");

        discard_diagnosis_session(&state, "discard-me").expect("session should discard");

        let load_error = load_diagnosis_session(&state, "discard-me")
            .expect_err("discarded session should not load");
        assert!(load_error.contains("File not found"));
    }

    #[test]
    fn asset_content_type_allows_common_image_formats_only() {
        assert_eq!(
            asset_content_type(Path::new("diagram.png")),
            Some("image/png")
        );
        assert_eq!(
            asset_content_type(Path::new("photo.JPEG")),
            Some("image/jpeg")
        );
        assert_eq!(
            asset_content_type(Path::new("clip.webp")),
            Some("image/webp")
        );
        assert_eq!(asset_content_type(Path::new("note.md")), None);
    }

    #[test]
    fn asset_content_type_allows_avif_images() {
        assert_eq!(
            asset_content_type(Path::new("screenshot.avif")),
            Some("image/avif")
        );
    }

    #[tokio::test]
    async fn submit_diagnosis_stream_reports_initial_failures() {
        let data_dir = temp_data_dir("submit_diagnosis_stream_reports_initial_failures");
        let root = temp_data_dir("submit_diagnosis_stream_reports_initial_failures_notes");
        write_settings_with_root(&data_dir, &root);
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = Router::new()
            .route("/diagnose", post(submit_diagnosis_handler))
            .with_state(state);
        let body = serde_json::json!({
            "session_id": "session-1",
            "question": "Which claim is true?",
            "correct_answer": "B",
            "user_answer": "A",
            "user_reasoning": "I guessed.",
            "note_path": root.join("missing-note.md").to_string_lossy()
        });

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/diagnose")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body.to_string()))
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");

        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body should be readable");
        let body_text = String::from_utf8(bytes.to_vec()).expect("SSE body should be utf8");

        assert!(body_text.contains("\"event\":\"error\""));
        assert!(body_text.contains("File does not exist"));
    }

    #[tokio::test]
    async fn follow_up_route_matches_session_id_path_segment() {
        let data_dir = temp_data_dir("follow_up_route_matches_session_id_path_segment");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/quiz/diagnose/session-abc/follow_up")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"user_reply":"why?"}"#))
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");

        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("SSE body should be readable");
        let body_text = String::from_utf8(bytes.to_vec()).expect("SSE body should be utf8");

        // A missing session streams an SSE error; the SPA fallback would answer
        // 405 (ServeDir does not accept POST) — the old `{param}` route bug.
        assert!(body_text.contains("\"event\":\"error\""));
        assert!(body_text.contains("Session session-abc not found"));
    }

    #[tokio::test]
    async fn report_route_matches_session_id_path_segment() {
        let data_dir = temp_data_dir("report_route_matches_session_id_path_segment");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let response = app
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/quiz/diagnose/session-abc/report")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");

        // A missing session maps to 404 JSON, not the SPA fallback's 200 HTML.
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body should be readable");
        let body_text = String::from_utf8(bytes.to_vec()).expect("body should be utf8");
        assert!(body_text.contains("Session session-abc not found"));
    }

    #[tokio::test]
    async fn save_and_fetch_media_roundtrip() {
        let data_dir = temp_data_dir("save_and_fetch_media_roundtrip");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/data/media?kind=video&file_name=lecture.mp4")
                    .body(Body::from(b"video-bytes".to_vec()))
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body should be readable");
        let saved: serde_json::Value = serde_json::from_slice(&bytes).expect("json body");
        let name = saved["name"].as_str().expect("name field").to_string();
        assert!(saved["path"].as_str().unwrap().contains("media"));

        let response = app
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(format!("/api/data/media?name={name}"))
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("video/mp4")
        );
    }

    #[tokio::test]
    async fn get_media_rejects_non_generated_names() {
        let data_dir = temp_data_dir("get_media_rejects_non_generated_names");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let response = app
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/data/media?name=../settings.json")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    fn event_name(event: &quiz_engine::DiagnosisStreamEvent) -> &'static str {
        match event {
            quiz_engine::DiagnosisStreamEvent::Phase { .. } => "phase",
            quiz_engine::DiagnosisStreamEvent::Initial { .. } => "initial",
            quiz_engine::DiagnosisStreamEvent::FollowUp { .. } => "follow_up",
            quiz_engine::DiagnosisStreamEvent::Report { .. } => "report",
            quiz_engine::DiagnosisStreamEvent::Error { .. } => "error",
        }
    }

    fn temp_data_dir(test_name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("knowtequiz-web-server-tests")
            .join(test_name)
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).expect("test temp dir should be created");
        dir
    }

    fn diagnosis_session(id: &str) -> DiagnosisSession {
        DiagnosisSession {
            session_id: id.to_string(),
            question: "What is ownership?".to_string(),
            user_answer: "A".to_string(),
            user_reasoning: "Because moves copy.".to_string(),
            note_path: "D:/notes/rust.md".to_string(),
            note_content: "Ownership note".to_string(),
            conversation: vec![],
            current_round: 0,
            max_rounds: 3,
            final_report: None,
        }
    }

    #[tokio::test]
    async fn resolve_note_path_accepts_file_inside_root() {
        let data_dir = temp_data_dir("resolve_note_path_accepts_file_inside_root_data");
        let root = temp_data_dir("resolve_note_path_accepts_file_inside_root_notes");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("note.md"), "# Hello").unwrap();
        write_settings_with_root(&data_dir, &root);

        let result =
            fs_service::resolve_note_path(&data_dir, &root.join("note.md").to_string_lossy()).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn resolve_note_path_rejects_file_outside_root() {
        let data_dir = temp_data_dir("resolve_note_path_rejects_file_outside_root_data");
        let root = temp_data_dir("resolve_note_path_rejects_file_outside_root_notes");
        let outside = temp_data_dir("resolve_note_path_rejects_file_outside_root_outside");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.txt"), "secret").unwrap();
        write_settings_with_root(&data_dir, &root);

        let result =
            fs_service::resolve_note_path(&data_dir, &outside.join("secret.txt").to_string_lossy())
                .await;
        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("outside the configured note root"));
    }

    #[tokio::test]
    async fn resolve_note_path_rejects_dotdot_traversal() {
        let data_dir = temp_data_dir("resolve_note_path_rejects_dotdot_traversal_data");
        let root = temp_data_dir("resolve_note_path_rejects_dotdot_traversal_notes");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("note.md"), "# Hello").unwrap();

        // Place a file in the parent directory of root (outside root)
        let outside_file = root.parent().unwrap().join("outside_secret.txt");
        std::fs::write(&outside_file, "secret").unwrap();
        write_settings_with_root(&data_dir, &root);

        let traversal = root.join("..").join("outside_secret.txt");
        let result = fs_service::resolve_note_path(&data_dir, &traversal.to_string_lossy()).await;
        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("outside the configured note root"));
    }

    #[tokio::test]
    async fn read_note_handler_accepts_markdown_file() {
        let data_dir = temp_data_dir("read_note_handler_accepts_markdown_file_data");
        let root = temp_data_dir("read_note_handler_accepts_markdown_file_notes");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("note.md"), "# Hello").unwrap();
        write_settings_with_root(&data_dir, &root);

        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let query = ReadNoteQuery {
            path: root.join("note.md").to_string_lossy().to_string(),
        };
        let result = read_note_handler(State(state), Query(query)).await;
        assert!(result.is_ok());
        assert_eq!(result.unwrap().0.content, "# Hello");
    }

    #[tokio::test]
    async fn read_note_handler_rejects_non_markdown_file() {
        let data_dir = temp_data_dir("read_note_handler_rejects_non_markdown_file_data");
        let root = temp_data_dir("read_note_handler_rejects_non_markdown_file_notes");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("secret.txt"), "secret").unwrap();
        write_settings_with_root(&data_dir, &root);

        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let query = ReadNoteQuery {
            path: root.join("secret.txt").to_string_lossy().to_string(),
        };
        let result = read_note_handler(State(state), Query(query)).await;
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Not a Markdown file"));
    }

    fn write_settings_with_root(data_dir: &Path, root: &Path) {
        let settings = serde_json::json!({
            "version": "1.0.0",
            "theme": "obsidian-dark",
            "ui_language": "zh-CN",
            "llm": {
                "provider": "openai-compatible",
                "base_url": "http://localhost:11434/v1",
                "api_key": "",
                "model": "qwen2.5:7b",
                "max_tokens": 4096,
                "temperature": 0.7
            },
            "ui": {
                "layout": {
                    "left_visible": true,
                    "right_visible": true,
                    "left_width": 280,
                    "right_width": 360
                }
            },
            "quiz": {
                "default_types": ["single", "short"],
                "default_language": "zh",
                "default_count": 5,
                "default_mode": "basic",
                "default_difficulty": "medium",
                "prompt_template": "default",
                "advanced": {
                    "max_diagnosis_rounds": 3,
                    "require_reasoning": true,
                    "show_diagnosis_report": true
                }
            },
            "workspace": {
                "root_path": root.to_string_lossy().to_string()
            }
        });
        std::fs::write(data_dir.join("settings.json"), settings.to_string()).unwrap();
    }

    #[tokio::test]
    async fn convert_document_route_converts_html_next_to_source() {
        let data_dir = temp_data_dir("convert_document_route_converts_html_next_to_source");
        let root = temp_dir_in(&data_dir, "notes");
        std::fs::create_dir_all(&root).expect("root");
        let source = root.join("guide.html");
        std::fs::write(
            &source,
            "<html><head><title>Guide</title></head><body><h1>Setup</h1><p>Install it.</p></body></html>",
        )
        .expect("html");
        write_settings_with_root(&data_dir, &root);

        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let body = serde_json::json!({ "source_path": source.to_string_lossy() });
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/documents/convert")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body.to_string()))
                    .expect("request"),
            )
            .await
            .expect("request completes");

        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body readable");
        let json: serde_json::Value =
            serde_json::from_slice(&bytes).expect("response should be json");
        assert_eq!(json["title"], "Guide");
        assert!(json["output_path"]
            .as_str()
            .expect("output_path")
            .ends_with("guide.html.md"));

        // The converted note is a real file next to the source, so the scan
        // pipeline will pick it up.
        assert!(
            std::fs::metadata(root.join("guide.html.md")).is_ok(),
            "converted note should exist next to the source"
        );
    }

    #[tokio::test]
    async fn document_status_route_reports_converted_and_stale() {
        let data_dir = temp_dir_in(
            &temp_data_dir("document_status_route_reports_converted_and_stale"),
            "root",
        );
        let root = data_dir.join("notes");
        std::fs::create_dir_all(&root).expect("root");
        let source = root.join("spec.docx");
        std::fs::write(&source, "PK").expect("source");
        write_settings_with_root(&data_dir, &root);

        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        // Before conversion.
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/api/documents/status?path={}",
                        urlencoding_minimal(&source.to_string_lossy())
                    ))
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("request completes");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["converted"], false);
        assert_eq!(json["stale"], false);

        // After conversion.
        std::fs::write(root.join("spec.docx.md"), "# Converted").expect("output");
        let response = app
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/api/documents/status?path={}",
                        urlencoding_minimal(&source.to_string_lossy())
                    ))
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("request completes");
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["converted"], true);
    }

    /// Minimal path -> percent-encoded path helper for query strings.
    fn urlencoding_minimal(path: &str) -> String {
        path.chars()
            .map(|c| match c {
                '/' | '\\' | ':' | ' ' => format!("%{:02X}", c as u32),
                _ => c.to_string(),
            })
            .collect()
    }

    fn temp_dir_in(data_dir: &Path, name: &str) -> PathBuf {
        let dir = data_dir.join(name);
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    fn seeded_llm_run(id: &str) -> crate::models::llm_run::LlmRunRecord {
        crate::models::llm_run::LlmRunRecord {
            id: id.to_string(),
            kind: crate::models::llm_run::LlmRunKind::Quiz,
            ts_start: "2026-10-12T12:00:00.000Z".to_string(),
            ts_end: "2026-10-12T12:00:01.000Z".to_string(),
            duration_ms: 1000,
            model: "test-model".to_string(),
            endpoint_host: "localhost:11434".to_string(),
            request_params: serde_json::json!({ "temperature": 0.3 }),
            usage: None,
            usage_source: crate::models::llm_run::LlmUsageSource::Unavailable,
            http_status: Some(200),
            error: None,
            prompt_file: None,
            response_file: None,
        }
    }

    #[tokio::test]
    async fn llm_runs_route_lists_records() {
        let data_dir = temp_data_dir("llm_runs_route_lists_records");
        llm_run_store::record_llm_run(&data_dir, &seeded_llm_run("run-1"))
            .expect("record should persist");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/llm/runs?limit=10")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");

        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body should be readable");
        let body_text = String::from_utf8(bytes.to_vec()).expect("body should be utf8");
        assert!(
            body_text.contains("run-1"),
            "list should include the run: {body_text}"
        );
        // The list view must never leak prompt/response file references.
        assert!(
            !body_text.contains("prompt_file"),
            "summary leaked prompt_file"
        );
        assert!(
            !body_text.contains("response_file"),
            "summary leaked response_file"
        );
    }

    #[tokio::test]
    async fn llm_run_detail_returns_record_but_not_file_contents() {
        let data_dir = temp_data_dir("llm_run_detail_returns_record_but_not_file_contents");
        llm_run_store::record_llm_run(&data_dir, &seeded_llm_run("run-1"))
            .expect("record should persist");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/llm/runs/run-1")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");

        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body should be readable");
        let body_text = String::from_utf8(bytes.to_vec()).expect("body should be utf8");
        assert!(
            body_text.contains("test-model"),
            "detail should include model"
        );
    }

    #[tokio::test]
    async fn llm_run_detail_returns_404_for_unknown_id() {
        let data_dir = temp_data_dir("llm_run_detail_returns_404_for_unknown_id");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/llm/runs/does-not-exist")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn llm_run_prompt_route_serves_text_with_nosniff() {
        let data_dir = temp_data_dir("llm_run_prompt_route_serves_text_with_nosniff");
        let mut run = seeded_llm_run("run-1");
        run.prompt_file =
            llm_run_store::write_debug_file(&data_dir, "quiz", "prompt", "PROMPT-BODY-123");
        llm_run_store::record_llm_run(&data_dir, &run).expect("record should persist");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/llm/runs/run-1/prompt")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");

        assert_eq!(response.status(), StatusCode::OK);
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .expect("content-type header should be set")
            .to_str()
            .expect("content-type should be ascii")
            .to_string();
        assert!(
            content_type.starts_with("text/plain"),
            "prompt should be text/plain, got {content_type}"
        );
        assert!(
            response
                .headers()
                .contains_key(header::X_CONTENT_TYPE_OPTIONS),
            "nosniff header must be set"
        );
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body should be readable");
        let body_text = String::from_utf8(bytes.to_vec()).expect("body should be utf8");
        assert!(body_text.contains("PROMPT-BODY-123"), "prompt body missing");
    }

    #[tokio::test]
    async fn llm_run_response_route_serves_raw_response() {
        let data_dir = temp_data_dir("llm_run_response_route_serves_raw_response");
        let mut run = seeded_llm_run("run-1");
        run.response_file =
            llm_run_store::write_debug_file(&data_dir, "quiz", "raw", "RAW-RESPONSE-XYZ");
        llm_run_store::record_llm_run(&data_dir, &run).expect("record should persist");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/llm/runs/run-1/response")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");

        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body should be readable");
        let body_text = String::from_utf8(bytes.to_vec()).expect("body should be utf8");
        assert!(
            body_text.contains("RAW-RESPONSE-XYZ"),
            "raw response missing"
        );
    }

    #[tokio::test]
    async fn llm_run_content_routes_return_empty_when_not_recorded() {
        let data_dir = temp_data_dir("llm_run_content_routes_return_empty_when_not_recorded");
        llm_run_store::record_llm_run(&data_dir, &seeded_llm_run("run-1"))
            .expect("record should persist");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        for uri in ["/api/llm/runs/run-1/prompt", "/api/llm/runs/run-1/response"] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(uri)
                        .body(Body::empty())
                        .expect("request should build"),
                )
                .await
                .expect("request should complete");
            assert_eq!(response.status(), StatusCode::OK, "{uri}");
            let bytes = to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("body should be readable");
            assert!(
                bytes.is_empty(),
                "{uri} should be empty when content was not recorded"
            );
        }
    }

    #[test]
    fn host_and_origin_guards_cover_ipv6_forms() {
        assert!(host_is_allowed(Some("[::1]")));
        assert!(host_is_allowed(Some("::1")));
        assert!(!host_is_allowed(Some("evil.example:14200")));
        assert!(origin_is_loopback("http://[::1]:14200"));
        assert!(!origin_is_loopback("https://evil.example"));
    }

    #[tokio::test]
    async fn router_rejects_cross_origin_and_adds_security_headers() {
        let data_dir = temp_data_dir("router_rejects_cross_origin_and_adds_security_headers");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let evil = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/data/backup")
                    .header(header::HOST, "127.0.0.1:14200")
                    .header(header::ORIGIN, "https://evil.example")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");
        assert_eq!(evil.status(), StatusCode::FORBIDDEN);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/settings")
                    .header(header::HOST, "127.0.0.1:14200")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get("x-frame-options")
                .and_then(|value| value.to_str().ok()),
            Some("DENY")
        );
    }

    #[tokio::test]
    async fn settings_route_redacts_the_api_key() {
        let data_dir = temp_data_dir("settings_route_redacts_the_api_key");
        let mut settings = config::get_settings_path(&data_dir).expect("default settings");
        settings.llm.api_key = "sk-secret".to_string();
        config::save_settings_path(&data_dir, &settings).expect("save");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/settings")
                    .header(header::HOST, "127.0.0.1:14200")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["llm"]["api_key"], "");
        assert_eq!(value["llm"]["has_api_key"], true);
    }

    #[tokio::test]
    async fn get_media_supports_range_requests() {
        let data_dir = temp_data_dir("get_media_supports_range_requests");
        let state = Arc::new(AppState {
            data_dir,
            diagnosis_sessions: Mutex::new(HashMap::new()),
        });
        let app = build_router(state, Path::new("../dist"));
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/data/media?kind=video&file_name=clip.mp4")
                    .body(Body::from(b"0123456789".to_vec()))
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let name = saved["name"].as_str().unwrap().to_string();

        let response = app
            .oneshot(
                Request::builder()
                    .uri(format!("/api/data/media?name={name}"))
                    .header(header::RANGE, "bytes=2-5")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("request should complete");
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(&body[..], b"2345");
    }
}
