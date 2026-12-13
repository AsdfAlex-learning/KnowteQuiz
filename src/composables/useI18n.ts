import { computed, type ComputedRef } from 'vue';
import { useSettingsStore } from '@/stores/settings';
import { activeLocale, translateKey } from '@/utils/locale';

export type TranslationKey = string;

export function useI18n(): {
  t: (key: TranslationKey, params?: Record<string, string | number>) => string;
  locale: ComputedRef<string>;
  availableLocales: { value: string; label: string }[];
  setLocale: (locale: string) => void;
} {
  const settingsStore = useSettingsStore();

  const locale = computed(() => activeLocale.value);

  const availableLocales = [
    { value: 'zh-CN', label: '简体中文' },
    { value: 'en', label: 'English' },
    { value: 'ja', label: '日本語' },
    { value: 'ko', label: '한국어' },
  ];

  function t(key: TranslationKey, params?: Record<string, string | number>): string {
    return translateKey(key, params);
  }

  function setLocale(newLocale: string) {
    void settingsStore
      .queueUpdate((s) => {
        s.ui_language = newLocale;
      })
      .catch(() => undefined);
  }

  return { t, locale, availableLocales, setLocale };
}
