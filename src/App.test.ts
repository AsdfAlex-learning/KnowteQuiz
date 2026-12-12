import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from './App.vue';
import { useExplorerStore } from './stores/explorer';
import { useLayoutStore } from './stores/layout';
import { useNavigationStore } from './stores/navigation';
import { useReaderStore } from './stores/reader';
import { useSettingsStore } from './stores/settings';

function mountApp() {
  const pinia = createPinia();
  setActivePinia(pinia);
  const layoutStore = useLayoutStore();
  const settingsStore = useSettingsStore();
  const explorerStore = useExplorerStore();
  const navigationStore = useNavigationStore();
  const readerStore = useReaderStore();

  vi.spyOn(layoutStore, 'loadLayout').mockResolvedValue();
  vi.spyOn(settingsStore, 'loadSettings').mockResolvedValue();
  vi.spyOn(explorerStore, 'restoreWorkspace').mockResolvedValue();
  vi.spyOn(navigationStore, 'restoreSelectedNote').mockResolvedValue();

  const wrapper = mount(App, { global: { plugins: [pinia] }, shallow: true });
  return { wrapper, readerStore };
}

describe('App reader scroll persistence', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('persists the scroll position of the note that is on screen', async () => {
    const { wrapper, readerStore } = mountApp();
    readerStore.currentNote = { path: '/notes/a.md', title: 'A', content: '# A', metadata: {} };
    const save = vi.spyOn(readerStore, 'saveScrollPosition').mockResolvedValue();

    await wrapper.get('[data-testid="reader-panel"]').trigger('scroll');
    await vi.advanceTimersByTimeAsync(600);

    expect(save).toHaveBeenCalledWith('/notes/a.md', 0);
  });

  it('ignores the scroll event fired while a note is loading', async () => {
    const { wrapper, readerStore } = mountApp();
    readerStore.currentNote = { path: '/notes/a.md', title: 'A', content: '# A', metadata: {} };
    readerStore.scrollTop = 1200;
    readerStore.loading = true;
    const save = vi.spyOn(readerStore, 'saveScrollPosition').mockResolvedValue();

    await wrapper.get('[data-testid="reader-panel"]').trigger('scroll');
    await vi.advanceTimersByTimeAsync(600);

    expect(save).not.toHaveBeenCalled();
    expect(readerStore.scrollTop).toBe(1200);
  });
});
