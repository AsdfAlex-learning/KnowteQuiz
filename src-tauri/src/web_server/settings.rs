//! Settings persistence and LLM endpoint configuration endpoints.

use axum::extract::{Json, State};
use serde::Deserialize;
use std::path::Path;
use std::sync::Arc;

use crate::errors::AppError;
use crate::models::settings::{LlmConfig, Settings};
use crate::services::llm_service::ConnectionTestResult;
use crate::services::{config, llm_service};
use crate::utils::blocking::blocking_call;

use super::AppState;

pub(super) async fn get_settings_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, AppError> {
    let data_dir = state.data_dir.clone();
    let settings =
        blocking_call("Get settings", move || config::get_settings_path(&data_dir)).await?;
    let has_api_key = !settings.llm.api_key.trim().is_empty();
    let mut value = serde_json::to_value(&settings)
        .map_err(|e| AppError::Internal(format!("Serialize settings: {e}")))?;
    value["llm"]["api_key"] = serde_json::Value::String(String::new());
    value["llm"]["has_api_key"] = serde_json::Value::Bool(has_api_key);
    Ok(Json(value))
}

pub(super) async fn save_settings_handler(
    State(state): State<Arc<AppState>>,
    Json(settings): Json<Settings>,
) -> Result<Json<bool>, AppError> {
    let data_dir = state.data_dir.clone();
    blocking_call("Save settings", move || {
        let mut incoming = settings;
        incoming.llm = fill_missing_api_key(&data_dir, incoming.llm)?;
        config::save_settings_path(&data_dir, &incoming)
    })
    .await?;
    Ok(Json(true))
}

pub(super) fn fill_missing_api_key(
    data_dir: &Path,
    mut llm: LlmConfig,
) -> Result<LlmConfig, AppError> {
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
pub(super) struct TestConnectionBody {
    llm: Option<LlmConfig>,
}

pub(super) async fn test_connection_handler(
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
pub(super) struct ListModelsRequest {
    #[serde(default)]
    llm: Option<LlmConfig>,
}

pub(super) async fn list_models_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ListModelsRequest>,
) -> Result<Json<Vec<String>>, AppError> {
    let effective = match request.llm {
        Some(pending) => fill_missing_api_key(&state.data_dir, pending)?,
        None => config::get_settings_path(&state.data_dir)?.llm,
    };
    Ok(Json(llm_service::list_models(&effective).await?))
}

pub(super) async fn probe_llm_handler(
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
