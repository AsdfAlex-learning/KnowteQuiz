import { createPinia, setActivePinia } from 'pinia';
import { describe, expect, it } from 'vitest';
import { translate } from './i18n';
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
