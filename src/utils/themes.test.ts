import { describe, expect, it } from 'vitest';
import {
  ACCENT_PRESETS,
  DEFAULT_THEME_PRESET_ID,
  LEGACY_PRESET_ALIASES,
  accentVariablesFor,
  contrastRatio,
  findThemePreset,
  normalizeHex,
} from './themes';

describe('accent presets', () => {
  it('has unique ids and a valid default', () => {
    const ids = ACCENT_PRESETS.map((preset) => preset.id);
    expect(new Set(ids).size).toBe(ids.length);
    expect(findThemePreset(DEFAULT_THEME_PRESET_ID)?.id).toBe('blue');
  });

  it('ships the Apple system blue as the default accent', () => {
    const preset = findThemePreset(DEFAULT_THEME_PRESET_ID);
    expect(preset?.accent).toBe('#007aff');
    expect(preset?.on).toBe('#ffffff');
  });

  it('keeps every preset accessible in both appearances', () => {
    for (const preset of ACCENT_PRESETS) {
      expect(contrastRatio(preset.on, preset.fill)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(preset.text, '#ffffff')).toBeGreaterThanOrEqual(4.5);
    }
  });

  it('maps legacy VS Code preset ids onto Apple accents', () => {
    expect(LEGACY_PRESET_ALIASES['vscode-dark-plus']).toBe('blue');
    expect(findThemePreset('vscode-monokai')?.id).toBe('green');
    expect(findThemePreset('vscode-solarized-dark')?.id).toBe('orange');
    expect(findThemePreset('unknown-preset')).toBeNull();
  });
});

describe('colour helpers', () => {
  it('normalizes six-digit hex values only', () => {
    expect(normalizeHex(' #00FF00 ')).toBe('#00ff00');
    expect(normalizeHex('#fff')).toBeNull();
    expect(normalizeHex('')).toBeNull();
    expect(normalizeHex(null)).toBeNull();
  });

  it('computes WCAG contrast ratios', () => {
    expect(contrastRatio('#ffffff', '#000000')).toBeCloseTo(21, 0);
    expect(contrastRatio('#007aff', '#ffffff')).toBeGreaterThan(3);
  });

  it('derives readable variables for a custom accent', () => {
    const light = accentVariablesFor('#00ff00', false);
    expect(light['--accent']).toBe('#00ff00');
    expect(contrastRatio(light['--accent-text'], '#ffffff')).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(light['--accent-on'], light['--accent-fill'])).toBeGreaterThanOrEqual(4.5);

    const dark = accentVariablesFor('#00ff00', true);
    expect(dark['--accent-text']).not.toBe(light['--accent-text']);
    expect(contrastRatio(dark['--accent-text'], '#1c1c1e')).toBeGreaterThanOrEqual(4.5);
    expect(dark['--accent-soft']).toContain('0.2');
    expect(light['--accent-soft']).toContain('0.12');
  });

  it('returns no variables for invalid accents', () => {
    expect(accentVariablesFor('not-a-colour', false)).toEqual({});
  });
});
