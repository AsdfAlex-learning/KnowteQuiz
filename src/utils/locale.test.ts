import { describe, expect, it } from 'vitest';
import { translateKey } from './locale';

describe('translateKey', () => {
  it('resolves a nested key and fills its params', () => {
    expect(translateKey('reader.words', { count: 3 }, 'en')).toBe('3 words');
  });

  it('prefers the singular variant when count is one', () => {
    expect(translateKey('reader.words', { count: 1 }, 'en')).toBe('1 word');
  });

  it('keeps the base key for counts other than one', () => {
    expect(translateKey('reader.words', { count: 0 }, 'en')).toBe('0 words');
    expect(translateKey('reader.words', { count: 2 }, 'en')).toBe('2 words');
  });

  it('falls back to the base key in locales without a singular variant', () => {
    expect(translateKey('reader.words', { count: 1 }, 'zh-CN')).toBe('1 字');
  });

  it('returns the key itself when nothing matches', () => {
    expect(translateKey('reader.does_not_exist', undefined, 'en')).toBe('reader.does_not_exist');
  });
});
