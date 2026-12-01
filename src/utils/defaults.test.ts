import { describe, expect, it, vi } from 'vitest';

describe('defaultSettings', () => {
  it('uses the production backend UI language default', async () => {
    const actual = await vi.importActual<typeof import('./defaults')>('./defaults');
    expect(actual.defaultSettings().ui_language).toBe('zh-CN');
  });
});
