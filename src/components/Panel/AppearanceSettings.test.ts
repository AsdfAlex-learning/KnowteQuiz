import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import AppearanceSettings from './AppearanceSettings.vue';
import { defaultSettings } from '@/utils/defaults';
import type { ThemeConfig } from '@/types/settings';

vi.mock('@/services/settings', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/services/settings')>();
  return { ...actual, saveMediaFile: vi.fn() };
});

function theme(): ThemeConfig {
  return defaultSettings().theme_config;
}

describe('AppearanceSettings', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('applies an Apple accent preset', async () => {
    const wrapper = mount(AppearanceSettings, { props: { modelValue: theme() } });

    const green = wrapper.findAll('button').find((button) => button.text().includes('Green'));
    await green?.trigger('click');

    const value = wrapper.emitted('update:modelValue')?.[0][0] as ThemeConfig;
    expect(value.preset).toBe('green');
    expect(value.accent_color).toBe('#34c759');
  });

  it('marks the accent custom when a colour is edited', async () => {
    const wrapper = mount(AppearanceSettings, { props: { modelValue: theme() } });

    await wrapper.find('#accent-color-input').setValue('#123456');

    const value = wrapper.emitted('update:modelValue')?.[0][0] as ThemeConfig;
    expect(value.preset).toBe('custom');
    expect(value.accent_color).toBe('#123456');
  });

  it('resets to the Apple defaults', async () => {
    const wrapper = mount(AppearanceSettings, { props: { modelValue: theme() } });

    const reset = wrapper.findAll('button').find((button) => button.text().includes('Reset'));
    await reset?.trigger('click');

    const value = wrapper.emitted('update:modelValue')?.[0][0] as ThemeConfig;
    expect(value.preset).toBe('blue');
    expect(value.background_color).toBe('');
    expect(value.accent_color).toBe('#007aff');
  });
});
