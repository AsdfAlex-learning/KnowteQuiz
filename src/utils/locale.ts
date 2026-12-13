import { ref } from 'vue';
import zhCN from '@/locales/zh-CN.json';
import en from '@/locales/en.json';
import ja from '@/locales/ja.json';
import ko from '@/locales/ko.json';

export const DEFAULT_LOCALE = 'zh-CN';

const messages: Record<string, Record<string, unknown>> = {
  'zh-CN': zhCN,
  en,
  ja,
  ko,
};

/**
 * Active UI language, mirrored from the settings store.
 *
 * This module stays free of store imports so services can translate without
 * pulling in the settings store (and with it an import cycle through the
 * services that store uses).
 */
export const activeLocale = ref(DEFAULT_LOCALE);

function getNestedValue(obj: Record<string, unknown>, path: string): string | undefined {
  const keys = path.split('.');
  let current: unknown = obj;
  for (const key of keys) {
    if (current === null || current === undefined || typeof current !== 'object') {
      return undefined;
    }
    current = (current as Record<string, unknown>)[key];
  }
  return typeof current === 'string' ? current : undefined;
}

/** Resolve a key for a locale, falling back to zh-CN and then to the key itself. */
export function translateKey(
  key: string,
  params?: Record<string, string | number>,
  locale: string = activeLocale.value
): string {
  const langMessages = messages[locale] || messages[DEFAULT_LOCALE];
  // A `<key>_one` variant is how a locale spells the singular; locales without
  // plural forms simply omit it and keep using the base key.
  const singularKey = params?.count === 1 ? `${key}_one` : null;

  let text = singularKey ? getNestedValue(langMessages, singularKey) : undefined;
  if (text === undefined && singularKey) {
    text = getNestedValue(messages[DEFAULT_LOCALE], singularKey);
  }
  if (text === undefined) {
    text = getNestedValue(langMessages, key);
  }
  if (text === undefined) {
    text = getNestedValue(messages[DEFAULT_LOCALE], key);
  }
  if (text === undefined) {
    return key;
  }

  if (params) {
    for (const [paramKey, paramValue] of Object.entries(params)) {
      text = text.replace(new RegExp(`\\{${paramKey}\\}`, 'g'), String(paramValue));
    }
  }

  return text;
}
