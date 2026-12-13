import { createPinia, setActivePinia } from 'pinia';
import { describe, expect, it } from 'vitest';
import { translate, translateEnum } from './i18n';
import { useSettingsStore } from '@/stores/settings';

describe('translate', () => {
  it('returns the message for the active locale', () => {
    setActivePinia(createPinia());
    useSettingsStore().settings.ui_language = 'zh-CN';

    expect(translate('common.retry', 'Retry')).toBe('重试');
  });

  it('falls back to the given English text for an unknown key', () => {
    setActivePinia(createPinia());

    expect(translate('does.not.exist', 'Fallback text')).toBe('Fallback text');
  });
});

describe('translateEnum', () => {
  it('translates a known value under the prefix', () => {
    setActivePinia(createPinia());
    useSettingsStore().settings.ui_language = 'zh-CN';

    expect(translateEnum('enums.mode', 'advanced')).toBe('高级');
  });

  it('falls back to the raw value when the value has no translation', () => {
    setActivePinia(createPinia());

    expect(translateEnum('enums.mode', 'unheard_of')).toBe('unheard_of');
  });

  it('prefers an explicit fallback over the raw value', () => {
    setActivePinia(createPinia());

    expect(translateEnum('appearance.accent', 'unheard_of', 'Unheard of')).toBe('Unheard of');
  });
});
