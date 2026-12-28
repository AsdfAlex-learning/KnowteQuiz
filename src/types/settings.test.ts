import { describe, expect, it } from 'vitest';
import contract from '../test/settings-contract.json';
import type { Settings } from './settings';

/**
 * The Rust config test (`src-tauri/src/services/config.rs`) validates the same
 * contract file from a fully populated `Settings` value. If either side's
 * schema drifts, one of the two tests fails.
 */
function collectShape(value: unknown, prefix: string, out: Record<string, string>): void {
  if (Array.isArray(value)) {
    out[prefix] = 'array';
    return;
  }
  if (value !== null && typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>);
    if (entries.length === 0) {
      out[prefix] = 'object';
      return;
    }
    for (const [key, child] of entries) {
      collectShape(child, prefix ? `${prefix}.${key}` : key, out);
    }
    return;
  }
  out[prefix] = value === null ? 'null' : typeof value;
}

// Every optional field is populated so the shape covers the whole schema. The
// literal is typed as `Settings`, so a field the interface does not know about
// fails type-checking, and a missing required field fails too.
const fullyPopulated: Settings = {
  version: '1.0.0',
  ui_language: 'zh-CN',
  llm: {
    provider: 'custom',
    base_url: 'http://127.0.0.1:14202/v1',
    api_key: 'sk-contract',
    model: 'stub-model',
    max_tokens: 4096,
    temperature: 0.7,
    supports_response_format: true,
    record_llm_io: true,
    verified_at: '2026-01-01T00:00:00.000Z',
  },
  ui: {
    layout: {
      left_visible: true,
      right_visible: true,
      left_width: 280,
      right_width: 360,
    },
    last_mode: 'reader',
  },
  quiz: {
    default_types: ['single', 'short'],
    default_language: 'zh',
    default_count: 5,
    default_mode: 'basic',
    default_difficulty: 'medium',
    prompt_template: 'default',
    advanced: {
      max_diagnosis_rounds: 3,
      require_reasoning: true,
      show_diagnosis_report: true,
    },
  },
  workspace: {
    root_path: '/notes',
    expanded_dirs: [],
    selected_path: '/notes/rust.md',
    scroll_positions: {},
    streak_days: 3,
    last_active_date: '2026-01-01',
  },
  theme_config: {
    preset: 'blue',
    background_color: '',
    accent_color: '#007aff',
    background_image: 'bg.png',
    glassmorphism: {
      enabled: false,
      opacity: 40,
      blur: 40,
      scope: 'global',
    },
    overlay_opacity: 0,
    background_video: 'bg.mp4',
    video_playing: true,
    video_time: 0,
  },
  exploration: { default_baseline: 50 },
  whiteboard: { detail: 'standard' },
  cors: { allow_origins: [] },
};

describe('settings schema contract', () => {
  it('matches src/test/settings-contract.json', () => {
    const shape: Record<string, string> = {};
    collectShape(fullyPopulated, '', shape);
    expect(shape).toEqual(contract.paths);
  });
});
