import { createPinia, setActivePinia } from 'pinia';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { defineComponent, nextTick } from 'vue';
import { mount } from '@vue/test-utils';
import { useTheme } from './useTheme';
import { useSettingsStore } from '@/stores/settings';
import { defaultSettings } from '@/utils/defaults';

describe('useTheme', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    document.body.removeAttribute('data-glassmorphism');
    document.documentElement.removeAttribute('data-accent');
    document.documentElement.removeAttribute('style');
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  function mountTheme() {
    const settingsStore = useSettingsStore();
    settingsStore.settings.theme_config = defaultSettings().theme_config;
    mount(
      defineComponent({
        setup() {
          useTheme();
          return () => null;
        },
      })
    );
    return settingsStore;
  }

  it('selects the persisted Apple accent preset', async () => {
    const settingsStore = mountTheme();
    await nextTick();

    expect(document.documentElement.dataset.accent).toBe('blue');

    settingsStore.settings.theme_config.preset = 'green';
    await nextTick();

    expect(document.documentElement.dataset.accent).toBe('green');
  });

  it('writes inline variables for custom accents and adapts to the system scheme', async () => {
    const darkQuery = {
      matches: false,
      media: '(prefers-color-scheme: dark)',
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    };
    vi.stubGlobal(
      'matchMedia',
      vi.fn(() => darkQuery)
    );

    const settingsStore = mountTheme();
    settingsStore.settings.theme_config.preset = 'custom';
    settingsStore.settings.theme_config.accent_color = '#ff1493';
    await nextTick();

    const style = document.documentElement.style;
    expect(document.documentElement.dataset.accent).toBe('custom');
    expect(style.getPropertyValue('--accent')).toBe('#ff1493');
    const lightText = style.getPropertyValue('--accent-text');

    darkQuery.matches = true;
    const changeListener = darkQuery.addEventListener.mock.calls[0]?.[1] as () => void;
    changeListener();
    await nextTick();

    expect(style.getPropertyValue('--accent-text')).not.toBe(lightText);
  });

  it('does not re-apply the theme when video playback state updates', async () => {
    const settingsStore = mountTheme();
    settingsStore.settings.theme_config.background_video = '/media/lecture.mp4';
    await nextTick();

    const setProperty = vi.spyOn(document.documentElement.style, 'setProperty');
    settingsStore.settings.theme_config.video_playing = true;
    settingsStore.settings.theme_config.video_time = 1.5;
    await nextTick();
    settingsStore.settings.theme_config.video_time = 2.5;
    await nextTick();
    settingsStore.settings.theme_config.video_playing = false;
    await nextTick();

    expect(setProperty).not.toHaveBeenCalled();
  });

  it('engages glass chrome for wallpapers and glassmorphism settings', async () => {
    const settingsStore = mountTheme();
    await nextTick();

    expect(document.body.hasAttribute('data-glassmorphism')).toBe(false);
    expect(document.documentElement.style.getPropertyValue('--glass-opacity')).toBe('0.4');
    expect(document.documentElement.style.getPropertyValue('--glass-blur')).toBe('40px');

    settingsStore.settings.theme_config.background_image = '/media/wallpaper.jpg';
    await nextTick();
    expect(document.body.getAttribute('data-glassmorphism')).toBe('global');

    settingsStore.settings.theme_config.background_image = null;
    settingsStore.settings.theme_config.glassmorphism.enabled = true;
    await nextTick();
    expect(document.body.getAttribute('data-glassmorphism')).toBe('global');

    settingsStore.settings.theme_config.glassmorphism.opacity = 65;
    settingsStore.settings.theme_config.glassmorphism.blur = 80;
    await nextTick();
    expect(document.documentElement.style.getPropertyValue('--glass-opacity')).toBe('0.65');
    expect(document.documentElement.style.getPropertyValue('--glass-blur')).toBe('60px');
  });

  it('reflects the glassmorphism scope in the body attribute', async () => {
    const settingsStore = mountTheme();
    settingsStore.settings.theme_config.glassmorphism.enabled = true;
    await nextTick();

    expect(document.body.getAttribute('data-glassmorphism')).toBe('global');

    settingsStore.settings.theme_config.glassmorphism.scope = 'content';
    await nextTick();

    expect(document.body.getAttribute('data-glassmorphism')).toBe('content');
  });
});
