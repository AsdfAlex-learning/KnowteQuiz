/**
 * Apple accent presets and colour math used to keep user-picked accents
 * accessible. Preset ids are persisted in `theme_config.preset`; legacy
 * VS Code preset ids map onto the closest Apple system colour so existing
 * settings survive the redesign.
 */

export interface AccentPreset {
  id: string;
  label: string;
  /** Decorative accent: focus rings, selection tints, progress fills. */
  accent: string;
  /** Background of filled controls; always paired with `on`. */
  fill: string;
  /** Accessible accent for text and glyphs (4.5:1 or more). */
  text: string;
  /** Label colour on top of `fill`. */
  on: string;
  /** Soft tint for selected rows and tinted controls. */
  soft: string;
}

export const ACCENT_PRESETS: AccentPreset[] = [
  {
    id: 'blue',
    label: 'Blue',
    accent: '#007aff',
    fill: '#0071ec',
    text: '#0062ce',
    on: '#ffffff',
    soft: 'rgba(0, 122, 255, 0.12)',
  },
  {
    id: 'purple',
    label: 'Purple',
    accent: '#af52de',
    fill: '#9a3fc9',
    text: '#8e3bb8',
    on: '#ffffff',
    soft: 'rgba(175, 82, 222, 0.14)',
  },
  {
    id: 'pink',
    label: 'Pink',
    accent: '#ff2d55',
    fill: '#d70043',
    text: '#c2003a',
    on: '#ffffff',
    soft: 'rgba(255, 45, 85, 0.12)',
  },
  {
    id: 'red',
    label: 'Red',
    accent: '#ff3b30',
    fill: '#d70015',
    text: '#d70015',
    on: '#ffffff',
    soft: 'rgba(255, 59, 48, 0.12)',
  },
  {
    id: 'orange',
    label: 'Orange',
    accent: '#ff9500',
    fill: '#ff9500',
    text: '#9a5a00',
    on: '#000000',
    soft: 'rgba(255, 149, 0, 0.14)',
  },
  {
    id: 'yellow',
    label: 'Yellow',
    accent: '#ffcc00',
    fill: '#ffcc00',
    text: '#8a6600',
    on: '#000000',
    soft: 'rgba(255, 204, 0, 0.18)',
  },
  {
    id: 'green',
    label: 'Green',
    accent: '#34c759',
    fill: '#1e7c36',
    text: '#1e7c36',
    on: '#ffffff',
    soft: 'rgba(52, 199, 89, 0.14)',
  },
  {
    id: 'graphite',
    label: 'Graphite',
    accent: '#8e8e93',
    fill: '#636366',
    text: '#5f5f63',
    on: '#ffffff',
    soft: 'rgba(142, 142, 147, 0.16)',
  },
];

export const DEFAULT_THEME_PRESET_ID = 'blue';

/** Settings written before the Apple redesign used VS Code palette ids. */
export const LEGACY_PRESET_ALIASES: Record<string, string> = {
  'vscode-dark-plus': 'blue',
  'vscode-dark-modern': 'blue',
  'vscode-light-plus': 'blue',
  'vscode-monokai': 'green',
  'vscode-solarized-dark': 'orange',
  'vscode-solarized-light': 'orange',
};

export function findThemePreset(id: string | null | undefined): AccentPreset | null {
  if (!id) return null;
  const resolved = LEGACY_PRESET_ALIASES[id] ?? id;
  return ACCENT_PRESETS.find((preset) => preset.id === resolved) ?? null;
}

/* ---------------- Colour math (WCAG 2.x) ---------------- */

export function normalizeHex(value: string | null | undefined): string | null {
  if (!value) return null;
  const match = value.trim().match(/^#([0-9a-fA-F]{6})$/);
  return match ? `#${match[1].toLowerCase()}` : null;
}

export function hexToRgb(hex: string): [number, number, number] {
  const value = hex.replace('#', '');
  return [0, 2, 4].map((i) => parseInt(value.slice(i, i + 2), 16)) as [number, number, number];
}

function rgbToHex(rgb: [number, number, number]): string {
  return `#${rgb.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('')}`;
}

function linearize(channel: number): number {
  const c = channel / 255;
  return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

export function relativeLuminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex);
  return 0.2126 * linearize(r) + 0.7152 * linearize(g) + 0.0722 * linearize(b);
}

export function contrastRatio(a: string, b: string): number {
  const l1 = relativeLuminance(a);
  const l2 = relativeLuminance(b);
  const [lighter, darker] = l1 > l2 ? [l1, l2] : [l2, l1];
  return (lighter + 0.05) / (darker + 0.05);
}

function mix(hex: string, target: string, amount: number): string {
  const from = hexToRgb(hex);
  const to = hexToRgb(target);
  return rgbToHex([0, 1, 2].map((i) => from[i] + (to[i] - from[i]) * amount) as [number, number, number]);
}

/** Darken a colour toward black in 6% steps until white text reaches 4.5:1. */
function fillForAccent(accent: string): { fill: string; on: string } {
  let fill = accent;
  for (let step = 0; step < 20; step += 1) {
    if (contrastRatio('#ffffff', fill) >= 4.5) return { fill, on: '#ffffff' };
    fill = mix(fill, '#000000', 0.08);
  }
  return { fill, on: contrastRatio('#ffffff', fill) >= 4.5 ? '#ffffff' : '#000000' };
}

/** Move text toward white (dark UI) or black (light UI) until it reaches 4.5:1. */
function textForAccent(accent: string, dark: boolean): string {
  const background = dark ? '#1c1c1e' : '#ffffff';
  let text = accent;
  for (let step = 0; step < 20; step += 1) {
    if (contrastRatio(text, background) >= 4.5) return text;
    text = mix(text, dark ? '#ffffff' : '#000000', 0.08);
  }
  return text;
}

/**
 * CSS variables for a custom accent (legacy `custom` settings or any accent
 * hex that is not one of the presets). Values are tuned for the appearance
 * that is currently active.
 */
export function accentVariablesFor(accent: string, dark: boolean): Record<string, string> {
  const hex = normalizeHex(accent);
  if (!hex) return {};
  const { fill, on } = fillForAccent(hex);
  const [r, g, b] = hexToRgb(hex);
  return {
    '--accent': hex,
    '--accent-fill': fill,
    '--accent-text': textForAccent(hex, dark),
    '--accent-on': on,
    '--accent-soft': `rgba(${r}, ${g}, ${b}, ${dark ? 0.2 : 0.12})`,
  };
}
