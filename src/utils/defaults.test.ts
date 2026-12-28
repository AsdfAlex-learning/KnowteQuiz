import { describe, expect, it, vi } from 'vitest';
import golden from '../test/settings-defaults.json';

describe('defaultSettings', () => {
  it('uses the production backend UI language default', async () => {
    const actual = await vi.importActual<typeof import('./defaults')>('./defaults');
    expect(actual.defaultSettings().ui_language).toBe('zh-CN');
  });

  it('matches the shared cross-runtime defaults golden', async () => {
    const { defaultSettings } = await vi.importActual<typeof import('./defaults')>('./defaults');
    const d = defaultSettings();

    expect({
      version: d.version,
      ui_language: d.ui_language,
      llm: {
        base_url: d.llm.base_url,
        model: d.llm.model,
        max_tokens: d.llm.max_tokens,
        temperature: d.llm.temperature,
      },
      quiz: {
        default_types: d.quiz.default_types,
        default_language: d.quiz.default_language,
        default_count: d.quiz.default_count,
        default_mode: d.quiz.default_mode,
        default_difficulty: d.quiz.default_difficulty,
        prompt_template: d.quiz.prompt_template,
        advanced: d.quiz.advanced,
      },
      theme_config: {
        preset: d.theme_config.preset,
        background_color: d.theme_config.background_color,
        accent_color: d.theme_config.accent_color,
      },
      exploration: d.exploration,
      whiteboard: d.whiteboard,
    }).toEqual(golden);
  });
});
