import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useSettingsStore } from './settings';
import * as settingsService from '../services/settings';
import * as quizService from '../services/quiz';
import { defaultSettings } from '../utils/defaults';
import { translate } from '../utils/i18n';

vi.mock('../services/settings', async () => {
  const { settingsServiceMock } = await import('../test/mocks');
  return settingsServiceMock();
});

vi.mock('../services/quiz', () => ({
  cleanupSessions: vi.fn(),
}));

describe('settings store', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({ ok: false }))
    );
  });

  it('delegates LLM connection testing to the settings service', async () => {
    vi.mocked(settingsService.testConnection).mockResolvedValue({
      ok: true,
      kind: 'ok',
      message: 'Connection successful',
      status: 200,
    });
    const store = useSettingsStore();

    const result = await store.testConnection();

    expect(settingsService.testConnection).toHaveBeenCalledOnce();
    expect(result.ok).toBe(true);
    expect(store.llmConnected).toBe(true);
    expect(store.llmConnectionResult?.message).toBe('Connection successful');
  });

  it('applies concurrent queue updates serially without losing mutations', async () => {
    vi.mocked(settingsService.getSettings).mockResolvedValue(defaultSettings());
    vi.mocked(settingsService.saveSettings).mockResolvedValue(true);
    const store = useSettingsStore();
    await store.loadSettings();

    await Promise.all([
      store.queueUpdate((s) => {
        s.workspace.scroll_positions = { '/notes/a.md': 10 };
      }),
      store.queueUpdate((s) => {
        s.ui.layout.left_width = 420;
      }),
    ]);

    expect(settingsService.saveSettings).toHaveBeenCalledTimes(2);
    // The second save carries the first mutation too: updates accumulate on
    // the shared settings object instead of clobbering each other.
    const lastSaved = vi.mocked(settingsService.saveSettings).mock.calls[1][0];
    expect(lastSaved.workspace.scroll_positions).toEqual({ '/notes/a.md': 10 });
    expect(lastSaved.ui.layout.left_width).toBe(420);
  });

  it('refuses to write defaults after a failed settings load and recovers on retry', async () => {
    vi.mocked(settingsService.getSettings).mockRejectedValueOnce(new Error('corrupt settings'));
    vi.mocked(settingsService.saveSettings).mockResolvedValue(true);
    const store = useSettingsStore();

    await store.loadSettings();
    expect(store.loaded).toBe(false);
    await expect(
      store.queueUpdate((s) => {
        s.workspace.scroll_positions = { '/notes/a.md': 10 };
      })
    ).rejects.toThrow(translate('settings_page.not_loaded', 'Settings are not loaded; refusing to overwrite them'));
    expect(settingsService.saveSettings).not.toHaveBeenCalled();

    vi.mocked(settingsService.getSettings).mockResolvedValue(defaultSettings());
    await store.loadSettings();
    expect(store.loaded).toBe(true);
    await store.queueUpdate((s) => {
      s.workspace.scroll_positions = { '/notes/a.md': 10 };
    });
    expect(settingsService.saveSettings).toHaveBeenCalledOnce();
  });

  it('keeps the last known-good settings when a later reload fails', async () => {
    const fixture = defaultSettings();
    fixture.ui_language = 'ja';
    vi.mocked(settingsService.getSettings).mockResolvedValueOnce(fixture);
    const store = useSettingsStore();
    await store.loadSettings();

    vi.mocked(settingsService.getSettings).mockRejectedValueOnce(new Error('temporary failure'));
    await store.loadSettings();

    expect(store.loaded).toBe(true);
    expect(store.settings.ui_language).toBe('ja');
    expect(store.error).toContain('temporary failure');
  });

  it('migrates legacy data-url theme media to stored files on load', async () => {
    const fixture = defaultSettings();
    fixture.theme_config.background_image = 'data:image/png;base64,AQID';
    vi.mocked(settingsService.getSettings).mockResolvedValue(fixture);
    vi.mocked(settingsService.saveMediaBytes).mockResolvedValue({
      name: 'abc.png',
      path: 'C:/data/media/abc.png',
      size_bytes: 3,
    });
    vi.mocked(settingsService.saveSettings).mockResolvedValue(true);
    const store = useSettingsStore();

    await store.loadSettings();
    await vi.waitFor(() => expect(settingsService.saveMediaBytes).toHaveBeenCalled());
    await vi.waitFor(() => expect(settingsService.saveSettings).toHaveBeenCalled());

    expect(settingsService.saveMediaBytes).toHaveBeenCalledWith(expect.any(Uint8Array), 'png', 'image');
    expect(store.settings.theme_config.background_image).toBe('C:/data/media/abc.png');
    const saved = vi.mocked(settingsService.saveSettings).mock.calls[0][0];
    expect(saved.theme_config.background_image).toBe('C:/data/media/abc.png');
  });

  it('stores data backup results for the settings panel', async () => {
    vi.mocked(settingsService.backupData).mockResolvedValue({
      backup_dir: 'C:/Users/Alex/AppData/Roaming/knowtequiz/backups/20260621-120000',
      files: ['settings.json', 'mistakes.json'],
    });
    const store = useSettingsStore();

    const result = await store.backupDataNow();

    expect(settingsService.backupData).toHaveBeenCalledOnce();
    expect(result.files).toEqual(['settings.json', 'mistakes.json']);
    expect(store.lastBackupResult?.backup_dir).toContain('backups');
    expect(store.error).toBeNull();
  });

  it('loads data file status for the settings panel', async () => {
    vi.mocked(settingsService.getDataStatus).mockResolvedValue({
      data_dir: 'C:/Users/Alex/AppData/Roaming/knowtequiz',
      files: [
        {
          name: 'settings.json',
          exists: true,
          size_bytes: 2048,
          modified_at: '2026-06-21T12:00:00Z',
        },
      ],
    });
    const store = useSettingsStore();

    await store.loadDataStatus();

    expect(settingsService.getDataStatus).toHaveBeenCalledOnce();
    expect(store.dataStatus?.files[0].name).toBe('settings.json');
    expect(store.dataStatusError).toBeNull();
  });

  it('stores restore results and reloads settings from disk', async () => {
    vi.mocked(settingsService.restoreLatestBackup).mockResolvedValue({
      backup_dir: 'C:/Users/Alex/AppData/Roaming/knowtequiz/backups/20260621-120000',
      pre_restore_backup_dir: 'C:/Users/Alex/AppData/Roaming/knowtequiz/backups/20260621-130000',
      files: ['settings.json', 'mistakes.json'],
    });
    const restoredSettings = defaultSettings();
    restoredSettings.ui_language = 'ja';
    vi.mocked(settingsService.getSettings).mockResolvedValue(restoredSettings);
    const store = useSettingsStore();

    const result = await store.restoreLatestBackupNow();

    expect(settingsService.restoreLatestBackup).toHaveBeenCalledOnce();
    expect(settingsService.getSettings).toHaveBeenCalledOnce();
    expect(result.files).toEqual(['settings.json', 'mistakes.json']);
    expect(store.lastRestoreResult?.backup_dir).toContain('20260621-120000');
    expect(store.settings.ui_language).toBe('ja');
    expect(store.loaded).toBe(true);
    expect(store.error).toBeNull();
  });

  it('surfaces a settings reload failure after restore', async () => {
    vi.mocked(settingsService.restoreLatestBackup).mockResolvedValue({
      backup_dir: 'C:/Users/Alex/AppData/Roaming/knowtequiz/backups/20260621-120000',
      pre_restore_backup_dir: 'C:/Users/Alex/AppData/Roaming/knowtequiz/backups/20260621-130000',
      files: ['settings.json'],
    });
    vi.mocked(settingsService.getSettings).mockRejectedValue(new Error('restored settings unreadable'));
    const store = useSettingsStore();

    await expect(store.restoreLatestBackupNow()).rejects.toThrow('restored settings unreadable');
    expect(store.error).toContain('restored settings unreadable');
  });
});

describe('settings store open data directory', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({ ok: false }))
    );
  });

  it('calls openDataDir service and clears previous errors', async () => {
    vi.mocked(settingsService.openDataDir).mockResolvedValue('/path/to/data');
    const store = useSettingsStore();
    store.openDirErr = 'previous error';

    await store.openDataDirNow();

    expect(settingsService.openDataDir).toHaveBeenCalledOnce();
    expect(store.openDirErr).toBeNull();
  });

  it('captures errors from the openDataDir service', async () => {
    vi.mocked(settingsService.openDataDir).mockRejectedValue(new Error('Failed to open data directory: access denied'));
    const store = useSettingsStore();

    await store.openDataDirNow();

    expect(store.openDirErr).toBe('Failed to open data directory: access denied');
  });

  it('handles non-Error exceptions when opening data directory', async () => {
    vi.mocked(settingsService.openDataDir).mockRejectedValue('Permission denied');
    const store = useSettingsStore();

    await store.openDataDirNow();

    expect(store.openDirErr).toBe('Permission denied');
  });
});

describe('settings store session cleanup', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({ ok: false }))
    );
  });

  it('delegates session cleanup to the quiz service and stores the result', async () => {
    vi.mocked(quizService.cleanupSessions).mockResolvedValue({
      deleted_count: 3,
      remaining_count: 2,
    });
    const store = useSettingsStore();

    await store.cleanupSessionsNow();

    expect(quizService.cleanupSessions).toHaveBeenCalledOnce();
    expect(store.cleanupResult).toEqual({ deleted_count: 3, remaining_count: 2 });
    expect(store.cleanupErr).toBeNull();
  });

  it('captures errors from session cleanup', async () => {
    vi.mocked(quizService.cleanupSessions).mockRejectedValue(new Error('Failed to read sessions directory'));
    const store = useSettingsStore();

    await store.cleanupSessionsNow();

    expect(store.cleanupErr).toBe('Failed to read sessions directory');
    expect(store.cleanupResult).toBeNull();
  });

  it('sets isCleaningUp true during cleanup and false after completing', async () => {
    vi.mocked(quizService.cleanupSessions).mockResolvedValue({
      deleted_count: 0,
      remaining_count: 1,
    });
    const store = useSettingsStore();

    const promise = store.cleanupSessionsNow();
    expect(store.isCleaningUp).toBe(true);
    await promise;
    expect(store.isCleaningUp).toBe(false);
  });
});
