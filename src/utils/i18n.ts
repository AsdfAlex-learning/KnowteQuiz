import { translateKey } from './locale';

/**
 * Translate outside a component setup (stores, services).
 *
 * Returns the given English text when the key is missing from every locale, so
 * a new message still reaches the user before its translations land.
 */
export function translate(key: string, fallback: string): string {
  const text = translateKey(key);
  return text === key ? fallback : text;
}

/**
 * Translate a value that comes from data, such as an enum written by our own
 * backend (`<prefix>.<value>`).
 *
 * Falls back to the raw value, so a value that predates its translation still
 * reads sensibly instead of leaking a key.
 */
export function translateEnum(prefix: string, value: string, fallback: string = value): string {
  const key = `${prefix}.${value}`;
  const text = translateKey(key);
  return text === key ? fallback : text;
}
