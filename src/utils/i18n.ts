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
