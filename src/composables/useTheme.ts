import { watch, onMounted, onUnmounted } from 'vue';
import { useSettingsStore } from '@/stores/settings';
import type { ThemeConfig } from '@/types/settings';
import { isTauri, convertFileSrc } from '@/services/tauri';
import { clampBlur } from '@/utils/glass';
import { accentVariablesFor, findThemePreset, normalizeHex } from '@/utils/themes';
import { rerenderMermaidIn } from '@/utils/mermaidRenderer';

const ACCENT_VARIABLES = ['--accent', '--accent-fill', '--accent-text', '--accent-on', '--accent-soft'] as const;

function prefersDark(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-color-scheme: dark)').matches;
}

/**
 * Applies the appearance to the document:
 * - `data-accent` selects one of the Apple system-colour presets in CSS.
 *   Custom or legacy accents are written as inline variables instead.
 * - Liquid Glass is a functional layer: it engages when the user enables the
 *   material or uses a wallpaper (otherwise the wallpaper would be hidden).
 * The scheme itself always follows the system; there is no app-level switch.
 */
function applyThemeToRoot(theme: ThemeConfig) {
  const root = document.documentElement;
  const dark = prefersDark();

  const preset = findThemePreset(theme.preset);
  const customAccent = preset ? null : normalizeHex(theme.accent_color);

  if (preset) {
    root.dataset.accent = preset.id;
    for (const name of ACCENT_VARIABLES) root.style.removeProperty(name);
  } else if (customAccent) {
    root.dataset.accent = 'custom';
    for (const [name, value] of Object.entries(accentVariablesFor(customAccent, dark))) {
      root.style.setProperty(name, value);
    }
  } else {
    root.dataset.accent = 'blue';
    for (const name of ACCENT_VARIABLES) root.style.removeProperty(name);
  }

  const glass = theme.glassmorphism;
  const hasWallpaper = Boolean(theme.background_image || theme.background_video);
  if (glass?.enabled || hasWallpaper) {
    document.body.setAttribute('data-glassmorphism', glass?.scope === 'content' ? 'content' : 'global');
  } else {
    document.body.removeAttribute('data-glassmorphism');
  }
  const opacity = Number(glass?.opacity);
  root.style.setProperty(
    '--glass-opacity',
    String(Number.isFinite(opacity) ? Math.min(1, Math.max(0, opacity / 100)) : 0.4)
  );
  root.style.setProperty('--glass-blur', `${clampBlur(glass?.blur)}px`);
}

export function getAssetUrl(assetPath: string | null): string {
  if (!assetPath) return '';
  if (assetPath.startsWith('data:') || assetPath.startsWith('http')) {
    return assetPath;
  }
  if (isTauri()) {
    return convertFileSrc(assetPath);
  }
  return assetPath;
}

export function useTheme() {
  const settingsStore = useSettingsStore();

  function applyTheme() {
    const theme = settingsStore.settings.theme_config;
    if (!theme) return;
    applyThemeToRoot(theme);
    void rerenderMermaidIn();
  }

  let schemeQuery: MediaQueryList | null = null;
  function onSchemeChange() {
    applyTheme();
  }

  onMounted(() => {
    applyTheme();
    if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
      schemeQuery = window.matchMedia('(prefers-color-scheme: dark)');
      schemeQuery.addEventListener('change', onSchemeChange);
    }
  });

  // Watch only the fields applyThemeToRoot consumes. video_time updates every
  // second during video playback and must not re-run theme application.
  const unwatch = watch(
    [
      () => settingsStore.settings.theme_config?.preset,
      () => settingsStore.settings.theme_config?.accent_color,
      () => settingsStore.settings.theme_config?.glassmorphism,
      () => settingsStore.settings.theme_config?.background_image,
      () => settingsStore.settings.theme_config?.background_video,
    ],
    () => {
      applyTheme();
    },
    { deep: true }
  );

  onUnmounted(() => {
    unwatch();
    schemeQuery?.removeEventListener('change', onSchemeChange);
  });

  return {
    getAssetUrl,
  };
}
