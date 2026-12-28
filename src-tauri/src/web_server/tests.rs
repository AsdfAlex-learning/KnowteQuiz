use super::notes::{asset_content_type, read_note_handler, ReadNoteQuery};
use super::quiz::{
    cache_diagnosis_session, discard_diagnosis_session, load_diagnosis_session,
    send_missing_session_error, submit_diagnosis_handler,
};
use super::security::{
    allowed_cors_origins, cors_origins, host_is_allowed, host_is_allowed_for_lan,
    lan_listener_addr, listener_addr, origin_is_loopback, origin_matches_host,
};
use super::{build_router, build_router_with_lan, AppState};

use axum::body::{to_bytes, Body};
use axum::extract::{Query, State};
use axum::http::{header, HeaderValue, Request, StatusCode};
use axum::routing::post;
use axum::Router;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tower::util::ServiceExt;

use crate::models::diagnosis::DiagnosisSession;
use crate::services::{config, diagnosis_session_service, fs_service, llm_run_store, quiz_engine};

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

    let loaded =
        load_diagnosis_session(&state, "session-from-disk").expect("session should load from disk");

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
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("response should be json");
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

#[test]
fn lan_listener_binds_all_interfaces() {
    assert_eq!(lan_listener_addr(14200), "0.0.0.0:14200");
}

#[test]
fn lan_host_policy_allows_private_ips_and_mdns_only() {
    // Loopback stays allowed.
    assert!(host_is_allowed_for_lan(Some("127.0.0.1:14200")));
    assert!(host_is_allowed_for_lan(Some("localhost:14200")));
    // Private LAN literals and .local hostnames are allowed.
    assert!(host_is_allowed_for_lan(Some("192.168.1.23:14200")));
    assert!(host_is_allowed_for_lan(Some("10.0.0.5:14200")));
    assert!(host_is_allowed_for_lan(Some("172.20.1.2:14200")));
    assert!(host_is_allowed_for_lan(Some("169.254.10.2:14200")));
    assert!(host_is_allowed_for_lan(Some("macbook.local:14200")));
    assert!(host_is_allowed_for_lan(Some("[fe80::1]:14200")));
    assert!(host_is_allowed_for_lan(Some("[fd12:3456::1]:14200")));
    // Public hostnames and public IPs stay rejected (DNS rebinding).
    assert!(!host_is_allowed_for_lan(Some("evil.example:14200")));
    assert!(!host_is_allowed_for_lan(Some("8.8.8.8:14200")));
    assert!(!host_is_allowed_for_lan(Some("172.32.0.1:14200")));
    assert!(!host_is_allowed_for_lan(Some("[2001:4860::8888]:14200")));
}

#[test]
fn lan_origin_policy_requires_same_origin() {
    let host = Some("192.168.1.23:14200");
    assert!(origin_matches_host("http://192.168.1.23:14200", host));
    assert!(!origin_matches_host("http://192.168.1.23:9999", host));
    assert!(!origin_matches_host("https://192.168.1.23:14200", host));
    assert!(!origin_matches_host("https://evil.example", host));
    assert!(!origin_matches_host("http://192.168.1.24:14200", host));
    assert!(!origin_matches_host("http://192.168.1.23:14200", None));
    assert!(origin_matches_host(
        "http://[fd12::1]:14200",
        Some("[fd12::1]:14200")
    ));
}

#[tokio::test]
async fn lan_router_serves_private_hosts_and_same_origin_mutations_only() {
    let data_dir = temp_data_dir("lan_router_serves_private_hosts");
    let state = Arc::new(AppState {
        data_dir,
        diagnosis_sessions: Mutex::new(HashMap::new()),
    });
    let lan_app = build_router_with_lan(state.clone(), Path::new("../dist"), true);
    let local_app = build_router(state, Path::new("../dist"));

    // Default (loopback-only) router still rejects a LAN Host.
    let rejected = local_app
        .oneshot(
            Request::builder()
                .uri("/api/settings")
                .header(header::HOST, "192.168.1.23:14200")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("request should complete");
    assert_eq!(rejected.status(), StatusCode::FORBIDDEN);

    // LAN router serves the SPA API for a private IP Host.
    let served = lan_app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/settings")
                .header(header::HOST, "192.168.1.23:14200")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("request should complete");
    assert_eq!(served.status(), StatusCode::OK);

    // Same-origin POST from the LAN page is allowed.
    let same_origin = lan_app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/data/backup")
                .header(header::HOST, "192.168.1.23:14200")
                .header(header::ORIGIN, "http://192.168.1.23:14200")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("request should complete");
    assert_eq!(same_origin.status(), StatusCode::OK);

    // Cross-origin POST from another origin is still rejected.
    let cross_origin = lan_app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/data/backup")
                .header(header::HOST, "192.168.1.23:14200")
                .header(header::ORIGIN, "https://evil.example")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("request should complete");
    assert_eq!(cross_origin.status(), StatusCode::FORBIDDEN);

    // DNS rebinding (public Host name) stays rejected even in LAN mode.
    let rebinding = lan_app
        .oneshot(
            Request::builder()
                .uri("/api/settings")
                .header(header::HOST, "evil.example:14200")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("request should complete");
    assert_eq!(rebinding.status(), StatusCode::FORBIDDEN);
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

#[tokio::test]
async fn prompt_template_routes_save_list_delete_roundtrip() {
    let data_dir = temp_data_dir("prompt_template_routes_roundtrip");
    let state = Arc::new(AppState {
        data_dir,
        diagnosis_sessions: Mutex::new(HashMap::new()),
    });
    let app = build_router(state, Path::new("../dist"));

    let template = serde_json::json!({
        "name": "my-set",
        "label": "My Set",
        "description": "custom",
        "quiz_template": "quiz",
        "diagnosis_initial_template": "initial",
        "diagnosis_followup_template": "followup",
        "diagnosis_report_template": "report"
    });
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/prompt-templates")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(template.to_string()))
                .expect("request should build"),
        )
        .await
        .expect("request should complete");
    assert_eq!(response.status(), StatusCode::OK);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/prompt-templates")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("request should complete");
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let sets: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let names: Vec<&str> = sets
        .as_array()
        .expect("sets array")
        .iter()
        .map(|set| set["name"].as_str().expect("name field"))
        .collect();
    assert_eq!(names, ["default", "creative", "strict", "my-set"]);
    let custom = sets.as_array().unwrap().last().unwrap();
    assert_eq!(custom["builtin"], serde_json::json!(false));
    assert_eq!(custom["customized"], serde_json::json!(true));

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/prompt-templates/my-set")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("request should complete");
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(bytes.as_ref(), b"true");

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/prompt-templates")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("request should complete");
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let sets: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(sets.as_array().expect("sets array").len(), 3);
}

#[tokio::test]
async fn prompt_template_save_rejects_invalid_payload() {
    let data_dir = temp_data_dir("prompt_template_save_rejects_invalid");
    let state = Arc::new(AppState {
        data_dir,
        diagnosis_sessions: Mutex::new(HashMap::new()),
    });
    let app = build_router(state, Path::new("../dist"));

    let template = serde_json::json!({
        "name": "   ",
        "label": "Broken",
        "description": "",
        "quiz_template": "quiz",
        "diagnosis_initial_template": "initial",
        "diagnosis_followup_template": "followup",
        "diagnosis_report_template": "report"
    });
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/prompt-templates")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(template.to_string()))
                .expect("request should build"),
        )
        .await
        .expect("request should complete");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}
