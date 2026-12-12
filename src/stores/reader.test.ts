import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useReaderStore } from './reader';
import { useSettingsStore } from './settings';
import * as noteService from '../services/note';
import * as settingsService from '../services/settings';
import { defaultSettings } from '../utils/defaults';

vi.mock('../services/note', async () => {
  const { noteServiceMock } = await import('../test/mocks');
  return noteServiceMock();
});

vi.mock('../services/settings', async () => {
  const { settingsServiceMock } = await import('../test/mocks');
  return settingsServiceMock();
});

describe('reader store scroll persistence', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('restores saved scroll position for the loaded note', async () => {
    const settings = defaultSettings();
    settings.workspace.scroll_positions = {
      '/notes/vue/reactivity.md': 420,
    };
    vi.mocked(settingsService.getSettings).mockResolvedValue(settings);
    vi.mocked(noteService.readNote).mockResolvedValue({
      path: '/notes/vue/reactivity.md',
      title: 'Reactivity',
      content: '# Reactivity',
      metadata: {},
    });
    const store = useReaderStore();

    await store.loadNote('/notes/vue/reactivity.md');

    expect(store.scrollTop).toBe(420);
  });

  it('loads note content even when scroll settings cannot be read', async () => {
    vi.mocked(settingsService.getSettings).mockRejectedValue(new Error('Failed to parse settings.json'));
    vi.mocked(noteService.readNote).mockResolvedValue({
      path: '/notes/vue/reactivity.md',
      title: 'Reactivity',
      content: '# Reactivity',
      metadata: {},
    });
    const store = useReaderStore();

    await store.loadNote('/notes/vue/reactivity.md');

    expect(store.currentNote?.title).toBe('Reactivity');
    expect(store.scrollTop).toBe(0);
    expect(store.error).toBeNull();
  });

  it('ignores stale note reads when a newer note finishes first', async () => {
    const settings = defaultSettings();
    vi.mocked(settingsService.getSettings).mockResolvedValue(settings);
    let resolveOld!: (note: Awaited<ReturnType<typeof noteService.readNote>>) => void;
    let resolveNew!: (note: Awaited<ReturnType<typeof noteService.readNote>>) => void;
    vi.mocked(noteService.readNote).mockImplementation(
      (path) =>
        new Promise((resolve) => {
          if (path === '/notes/old.md') {
            resolveOld = resolve;
          } else {
            resolveNew = resolve;
          }
        })
    );
    const store = useReaderStore();

    const oldLoad = store.loadNote('/notes/old.md');
    const newLoad = store.loadNote('/notes/new.md');
    resolveNew({
      path: '/notes/new.md',
      title: 'New',
      content: '# New',
      metadata: {},
    });

    await expect(newLoad).resolves.toBe(true);
    resolveOld({
      path: '/notes/old.md',
      title: 'Old',
      content: '# Old',
      metadata: {},
    });

    await expect(oldLoad).resolves.toBe(false);
    expect(store.currentNote?.path).toBe('/notes/new.md');
    expect(store.loading).toBe(false);
  });

  it('ignores an in-flight note read after the reader is cleared', async () => {
    const settings = defaultSettings();
    vi.mocked(settingsService.getSettings).mockResolvedValue(settings);
    let resolveNote!: (note: Awaited<ReturnType<typeof noteService.readNote>>) => void;
    vi.mocked(noteService.readNote).mockReturnValue(
      new Promise((resolve) => {
        resolveNote = resolve;
      })
    );
    const store = useReaderStore();

    const load = store.loadNote('/notes/old.md');
    store.clearNote();
    resolveNote({
      path: '/notes/old.md',
      title: 'Old',
      content: '# Old',
      metadata: {},
    });

    await expect(load).resolves.toBe(false);
    expect(store.currentNote).toBeNull();
    expect(store.scrollTop).toBe(0);
  });

  it('persists scroll position by note path', async () => {
    const settings = defaultSettings();
    settings.workspace.selected_path = '/notes/vue/reactivity.md';
    vi.mocked(settingsService.getSettings).mockResolvedValue(settings);
    vi.mocked(settingsService.saveSettings).mockResolvedValue(true);
    await useSettingsStore().loadSettings();
    const store = useReaderStore();

    await store.saveScrollPosition('/notes/vue/reactivity.md', 640);

    expect(settingsService.saveSettings).toHaveBeenCalledWith({
      ...settings,
      workspace: {
        ...settings.workspace,
        scroll_positions: {
          '/notes/vue/reactivity.md': 640,
        },
      },
    });
  });

  it('records scroll persistence errors without throwing', async () => {
    vi.mocked(settingsService.getSettings).mockResolvedValue(defaultSettings());
    await useSettingsStore().loadSettings();
    vi.mocked(settingsService.saveSettings).mockRejectedValue(new Error('Failed to parse settings.json'));
    const store = useReaderStore();

    await expect(store.saveScrollPosition('/notes/vue/reactivity.md', 640)).resolves.toBeUndefined();

    expect(store.error).toContain('Failed to parse settings.json');
  });
});

describe('reader store load failures', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('records the failed path so the reader can retry it', async () => {
    vi.mocked(noteService.readNote).mockRejectedValue(new Error('File not found'));
    const store = useReaderStore();

    await expect(store.loadNote('/notes/missing.md')).resolves.toBe(false);

    expect(store.loadError).toContain('File not found');
    expect(store.failedPath).toBe('/notes/missing.md');
    expect(store.currentNote).toBeNull();
  });

  it('clears the failure once a later note loads', async () => {
    vi.mocked(noteService.readNote).mockRejectedValueOnce(new Error('File not found'));
    vi.mocked(settingsService.getSettings).mockResolvedValue(defaultSettings());
    const store = useReaderStore();

    await store.loadNote('/notes/missing.md');
    vi.mocked(noteService.readNote).mockResolvedValue({
      path: '/notes/vue/reactivity.md',
      title: 'Reactivity',
      content: '# Reactivity',
      metadata: {},
    });
    await store.loadNote('/notes/vue/reactivity.md');

    expect(store.loadError).toBeNull();
    expect(store.failedPath).toBeNull();
  });

  it('clears the failure when the reader is cleared', async () => {
    vi.mocked(noteService.readNote).mockRejectedValue(new Error('File not found'));
    const store = useReaderStore();

    await store.loadNote('/notes/missing.md');
    store.clearNote();

    expect(store.loadError).toBeNull();
    expect(store.failedPath).toBeNull();
  });

  it('does not report a failure for a superseded load', async () => {
    vi.mocked(settingsService.getSettings).mockResolvedValue(defaultSettings());
    let rejectOld!: (reason: Error) => void;
    vi.mocked(noteService.readNote).mockImplementation((path) =>
      path === '/notes/old.md'
        ? new Promise((_resolve, reject) => {
            rejectOld = reject;
          })
        : Promise.resolve({
            path: '/notes/new.md',
            title: 'New',
            content: '# New',
            metadata: {},
          })
    );
    const store = useReaderStore();

    const oldLoad = store.loadNote('/notes/old.md');
    await store.loadNote('/notes/new.md');
    rejectOld(new Error('File not found'));
    await oldLoad;

    expect(store.loadError).toBeNull();
    expect(store.failedPath).toBeNull();
    expect(store.currentNote?.path).toBe('/notes/new.md');
  });
});
