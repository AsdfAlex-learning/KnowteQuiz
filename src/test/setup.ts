import { vi } from 'vitest';

vi.mock('@/utils/defaults', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/utils/defaults')>();
  return {
    ...actual,
    defaultSettings: () => ({ ...actual.defaultSettings(), ui_language: 'en' }),
  };
});
