import { describe, expect, it } from 'vitest';
import en from './en.json';
import zhCN from './zh-CN.json';
import ja from './ja.json';
import ko from './ko.json';

type JsonTree = Record<string, unknown>;

const SINGULAR_SUFFIX = '_one';

function flattenKeys(tree: JsonTree, prefix = ''): string[] {
  return Object.entries(tree).flatMap(([key, value]) =>
    typeof value === 'object' && value !== null
      ? flattenKeys(value as JsonTree, `${prefix}${key}.`)
      : [`${prefix}${key}`]
  );
}

function isSingular(key: string): boolean {
  return key.endsWith(SINGULAR_SUFFIX);
}

describe('locale files', () => {
  it('keeps all locales key-par with en', () => {
    const enKeys = flattenKeys(en)
      .filter((key) => !isSingular(key))
      .sort();
    expect(flattenKeys(zhCN).sort()).toEqual(enKeys);
    expect(flattenKeys(ja).sort()).toEqual(enKeys);
    expect(flattenKeys(ko).sort()).toEqual(enKeys);
  });

  it('only adds singular variants that extend an existing key', () => {
    const enSingular = new Set(flattenKeys(en).filter(isSingular));

    for (const locale of [en, zhCN, ja, ko]) {
      const keys = new Set(flattenKeys(locale));
      for (const key of keys) {
        if (!isSingular(key)) continue;
        expect(keys).toContain(key.slice(0, -SINGULAR_SUFFIX.length));
        expect(enSingular).toContain(key);
      }
    }
  });
});
