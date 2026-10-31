import { vi } from 'vitest';

export function settingsServiceMock(overrides: Record<string, unknown> = {}) {
  return {
    getSettings: vi.fn(),
    saveSettings: vi.fn(),
    testConnection: vi.fn(),
    backupData: vi.fn(),
    getDataStatus: vi.fn(),
    restoreLatestBackup: vi.fn(),
    openDataDir: vi.fn(),
    probeLlm: vi.fn(),
    listLlmModels: vi.fn(),
    saveMediaFile: vi.fn(),
    saveMediaBytes: vi.fn(),
    ...overrides,
  };
}

export function noteServiceMock(overrides: Record<string, unknown> = {}) {
  return {
    selectFolder: vi.fn(),
    listDirectories: vi.fn(),
    scanNotes: vi.fn(),
    readNote: vi.fn(),
    ...overrides,
  };
}
