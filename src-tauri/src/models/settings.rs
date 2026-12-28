use crate::models::quiz::QuestionType;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub provider: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub max_tokens: u32,
    pub temperature: f64,
    /// Persisted result of the last `probe_llm` run: whether the endpoint
    /// accepts `response_format: json_object`. `None` = never probed (the
    /// legacy base_url heuristic applies in `call_llm`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supports_response_format: Option<bool>,
    /// Whether to persist the prompt and raw response of each LLM call under
    /// `debug/` (referenced from `llm_runs.jsonl`). Metadata (timing, token
    /// usage, status) is always recorded regardless of this flag.
    #[serde(default = "default_record_llm_io")]
    pub record_llm_io: bool,
    /// When this endpoint last passed a connection test.
    ///
    /// `None` means "never verified" — the status indicator must not infer
    /// readiness from the URL alone (a pre-filled local address is not evidence
    /// that anything is listening). Cleared automatically when `base_url`
    /// changes to a value that has not been tested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_at: Option<String>,
}

fn default_record_llm_io() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiLayout {
    pub left_visible: bool,
    pub right_visible: bool,
    pub left_width: u32,
    pub right_width: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AdvancedConfig {
    #[serde(default = "default_max_diagnosis_rounds")]
    pub max_diagnosis_rounds: u32,
    #[serde(default = "default_require_reasoning")]
    pub require_reasoning: bool,
    #[serde(default = "default_show_diagnosis_report")]
    pub show_diagnosis_report: bool,
}

fn default_max_diagnosis_rounds() -> u32 {
    3
}

fn default_require_reasoning() -> bool {
    true
}

fn default_show_diagnosis_report() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizDefaults {
    pub default_types: Vec<QuestionType>,
    #[serde(default = "default_language")]
    pub default_language: String,
    pub default_count: u32,
    #[serde(default = "default_mode")]
    pub default_mode: String,
    #[serde(default = "default_difficulty")]
    pub default_difficulty: String,
    #[serde(default = "default_prompt_template")]
    pub prompt_template: String,
    #[serde(default)]
    pub advanced: AdvancedConfig,
}

fn default_language() -> String {
    "zh".to_string()
}

fn default_mode() -> String {
    "basic".to_string()
}

fn default_difficulty() -> String {
    "medium".to_string()
}

fn default_prompt_template() -> String {
    "default".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WorkspaceState {
    #[serde(default)]
    pub root_path: Option<String>,
    #[serde(default)]
    pub expanded_dirs: Vec<String>,
    #[serde(default)]
    pub selected_path: Option<String>,
    #[serde(default)]
    pub scroll_positions: HashMap<String, u32>,
    #[serde(default)]
    pub streak_days: u32,
    #[serde(default)]
    pub last_active_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlassmorphismConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_glass_opacity")]
    pub opacity: u32,
    #[serde(default = "default_glass_blur")]
    pub blur: u32,
    #[serde(default = "default_glass_scope")]
    pub scope: String,
}

impl Default for GlassmorphismConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            opacity: default_glass_opacity(),
            blur: default_glass_blur(),
            scope: default_glass_scope(),
        }
    }
}

fn default_glass_opacity() -> u32 {
    40
}

fn default_glass_blur() -> u32 {
    40
}

fn default_glass_scope() -> String {
    "global".to_string()
}

fn default_overlay_opacity() -> u32 {
    0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeConfig {
    /// Accent preset id (Apple system colour). Missing on settings written
    /// before presets existed, in which case the frontend derives the accent
    /// from `accent_color` (`custom`).
    #[serde(default)]
    pub preset: String,
    #[serde(default = "default_bg_color")]
    pub background_color: String,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(default)]
    pub background_image: Option<String>,
    #[serde(default)]
    pub glassmorphism: GlassmorphismConfig,
    #[serde(default = "default_overlay_opacity")]
    pub overlay_opacity: u32,
    #[serde(default)]
    pub background_video: Option<String>,
    #[serde(default = "default_video_playing")]
    pub video_playing: bool,
    #[serde(default = "default_video_time")]
    pub video_time: f64,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            preset: default_theme_preset(),
            background_color: default_bg_color(),
            accent_color: default_accent_color(),
            background_image: None,
            glassmorphism: GlassmorphismConfig::default(),
            overlay_opacity: default_overlay_opacity(),
            background_video: None,
            video_playing: default_video_playing(),
            video_time: default_video_time(),
        }
    }
}

fn default_theme_preset() -> String {
    "blue".to_string()
}

fn default_video_playing() -> bool {
    true
}

fn default_video_time() -> f64 {
    0.0
}

fn default_bg_color() -> String {
    // Empty = follow the system background; a value only acts as the
    // wallpaper backdrop.
    String::new()
}

fn default_accent_color() -> String {
    "#007aff".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub version: String,
    #[serde(default = "default_ui_language")]
    pub ui_language: String,
    pub llm: LlmConfig,
    pub ui: UiLayoutContainer,
    pub quiz: QuizDefaults,
    #[serde(default)]
    pub workspace: WorkspaceState,
    #[serde(default)]
    pub theme_config: ThemeConfig,
    #[serde(default)]
    pub exploration: ExplorationSettings,
    #[serde(default)]
    pub whiteboard: WhiteboardSettings,
    #[serde(default)]
    pub cors: CorsSettings,
}

/// Exploration-mode defaults that survive between sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExplorationSettings {
    /// Last baseline chosen on the onboarding slider (0 = from zero,
    /// 100 = already advanced).
    #[serde(default = "default_baseline_level")]
    pub default_baseline: u32,
}

impl Default for ExplorationSettings {
    fn default() -> Self {
        Self {
            default_baseline: default_baseline_level(),
        }
    }
}

pub fn default_baseline_level() -> u32 {
    50
}

/// Whiteboard rendering preferences shared by the exploration whiteboard and
/// the diagnosis chat. `detail` also drives how much output-token budget the
/// LLM calls that may produce visualisations are given.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhiteboardSettings {
    /// One of `concise` | `standard` | `detailed`. Unknown values fall back
    /// to `standard` at use sites, so this stays forward compatible.
    #[serde(default = "default_whiteboard_detail")]
    pub detail: String,
}

impl Default for WhiteboardSettings {
    fn default() -> Self {
        Self {
            detail: default_whiteboard_detail(),
        }
    }
}

pub fn default_whiteboard_detail() -> String {
    "standard".to_string()
}

fn default_ui_language() -> String {
    "zh-CN".to_string()
}

/// Browser origins permitted to call the web API in addition to the built-in
/// dev origins. Empty by default — external browser plugins / custom pages
/// must be allow-listed here before they can fetch LLM run data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CorsSettings {
    #[serde(default)]
    pub allow_origins: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiLayoutContainer {
    pub layout: UiLayout,
    /// Which top-level workspace mode the user was last in. Unknown values are
    /// treated as `reader` by the frontend, so adding modes stays backward
    /// compatible.
    #[serde(default = "default_ui_mode")]
    pub last_mode: String,
}

pub fn default_ui_mode() -> String {
    "reader".to_string()
}
