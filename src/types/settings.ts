import type { QuestionType, QuizDifficulty } from './quiz';

export interface LlmConfig {
  provider: string;
  base_url: string;
  api_key: string;
  /** Web-mode GET redacts the key; true means a key is stored server-side. */
  has_api_key?: boolean;
  model: string;
  max_tokens: number;
  temperature: number;
  /** Persisted result of the last capability probe; `null`/absent = never probed. */
  supports_response_format?: boolean | null;
  /** Whether to persist prompt/raw response of each LLM call under `debug/`. */
  record_llm_io?: boolean;
  /**
   * When this endpoint last passed a connection test. `null` means never
   * verified — the status indicator must not infer readiness from the URL.
   */
  verified_at?: string | null;
}

export type SettingsLLM = LlmConfig;

export interface UiLayout {
  left_visible: boolean;
  right_visible: boolean;
  left_width: number;
  right_width: number;
}

/** Top-level workspace mode. Unknown persisted values fall back to `reader`. */
export type ViewMode = 'reader' | 'exploration';

export interface UiLayoutContainer {
  layout: UiLayout;
  /** Mode the user was last in. */
  last_mode?: ViewMode;
}

export interface AdvancedConfig {
  max_diagnosis_rounds: number;
  require_reasoning: boolean;
  show_diagnosis_report: boolean;
}

export interface QuizDefaults {
  default_types: QuestionType[];
  default_language: string;
  default_count: number;
  default_mode: string;
  default_difficulty: QuizDifficulty;
  prompt_template: string;
  advanced: AdvancedConfig;
}

export type SettingsQuiz = QuizDefaults;

export interface WorkspaceState {
  root_path?: string | null;
  expanded_dirs: string[];
  selected_path?: string | null;
  scroll_positions: Record<string, number>;
  streak_days?: number;
  last_active_date?: string | null;
}

export interface ConnectionTestResult {
  ok: boolean;
  kind: 'ok' | 'auth' | 'model' | 'server' | 'network' | 'unknown';
  message: string;
  status?: number | null;
}

export interface DataBackupResult {
  backup_dir: string;
  files: string[];
}

export interface DataRestoreResult {
  backup_dir: string;
  pre_restore_backup_dir: string;
  files: string[];
}

export interface DataFileStatus {
  name: string;
  exists: boolean;
  size_bytes: number;
  modified_at?: string | null;
}

export interface DataStatus {
  data_dir: string;
  files: DataFileStatus[];
}

export interface GlassmorphismConfig {
  enabled: boolean;
  opacity: number;
  blur: number;
  scope: 'global' | 'content';
}

export interface ThemeConfig {
  /** Accent preset id (`blue`, `green`, …); `custom` or empty uses `accent_color`. */
  preset?: string;
  /** Wallpaper backdrop; empty follows the system background. */
  background_color: string;
  accent_color: string;
  background_image: string | null;
  glassmorphism: GlassmorphismConfig;
  overlay_opacity: number;
  background_video: string | null;
  video_playing: boolean;
  video_time: number;
}

/**
 * Extra browser origins permitted to call the web API (in addition to the
 * built-in Vite dev origins). Empty = external browser tools are blocked.
 * Changing this requires a web-server restart.
 */
export interface CorsSettings {
  allow_origins: string[];
}

/** Exploration-mode defaults that survive between sessions. */
export interface ExplorationSettings {
  /** Last baseline chosen on the onboarding slider (0 = from zero). */
  default_baseline: number;
}

/** Whiteboard rendering preferences shared by exploration and diagnosis. */
export type WhiteboardDetail = 'concise' | 'standard' | 'detailed';

export interface WhiteboardSettings {
  /** How rich LLM-generated whiteboards may be; `concise` disables interactive blocks. */
  detail: WhiteboardDetail;
}

export interface Settings {
  version: string;
  ui_language: string;
  llm: LlmConfig;
  ui: UiLayoutContainer;
  quiz: QuizDefaults;
  workspace: WorkspaceState;
  theme_config: ThemeConfig;
  exploration: ExplorationSettings;
  whiteboard: WhiteboardSettings;
  cors: CorsSettings;
}
