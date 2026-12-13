import { defineStore } from 'pinia';
import { ref } from 'vue';
import { useExplorerStore } from './explorer';
import { useReaderStore } from './reader';
import { selectFolder } from '../services/note';

export const useNavigationStore = defineStore('navigation', () => {
  const opening = ref(false);
  const error = ref<string | null>(null);
  // Only the newest open may write `error` or release `opening`; a superseded one
  // still finishing its read must not clear the flag the newer open depends on.
  let activeOpenId = 0;

  async function openNote(path: string) {
    const openId = ++activeOpenId;
    opening.value = true;
    error.value = null;
    const explorerStore = useExplorerStore();
    const readerStore = useReaderStore();
    try {
      const loaded = await readerStore.loadNote(path);
      if (openId !== activeOpenId) return;
      if (!loaded) {
        error.value = readerStore.error;
        return;
      }
      await explorerStore.selectPath(path);
    } catch (e) {
      if (openId !== activeOpenId) return;
      error.value = e instanceof Error ? e.message : String(e);
    } finally {
      if (openId === activeOpenId) opening.value = false;
    }
  }

  /// Select a document (PDF/DOCX/PPTX/HTML). No I/O — the reader shows a
  /// conversion prompt instead of rendering the file as Markdown.
  async function openDocument(path: string) {
    activeOpenId += 1;
    opening.value = false;
    error.value = null;
    const explorerStore = useExplorerStore();
    const readerStore = useReaderStore();
    readerStore.openDocumentPath(path);
    await explorerStore.selectPath(path);
  }

  async function openRootPath(path: string) {
    const openId = ++activeOpenId;
    opening.value = true;
    error.value = null;
    const explorerStore = useExplorerStore();
    const readerStore = useReaderStore();
    const previousRoot = explorerStore.rootPath;
    try {
      await explorerStore.openRootPath(path);
      if (openId !== activeOpenId) return;
      if (previousRoot !== explorerStore.rootPath) {
        readerStore.clearNote();
      }
    } catch (e) {
      if (openId !== activeOpenId) return;
      error.value = e instanceof Error ? e.message : String(e);
    } finally {
      if (openId === activeOpenId) opening.value = false;
    }
  }

  async function restoreSelectedNote() {
    const explorerStore = useExplorerStore();
    const readerStore = useReaderStore();
    if (!explorerStore.selectedPath) return;

    const openId = ++activeOpenId;
    opening.value = true;
    error.value = null;
    try {
      const loaded = await readerStore.loadNote(explorerStore.selectedPath);
      if (openId !== activeOpenId) return;
      if (!loaded) {
        error.value = readerStore.error;
        await explorerStore.clearSelectedPath();
      }
    } catch (e) {
      if (openId !== activeOpenId) return;
      error.value = e instanceof Error ? e.message : String(e);
    } finally {
      if (openId === activeOpenId) opening.value = false;
    }
  }

  async function chooseFolder() {
    try {
      const path = await selectFolder();
      if (path) {
        await openRootPath(path);
      }
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e);
    }
  }

  return {
    opening,
    error,
    openNote,
    openDocument,
    openRootPath,
    restoreSelectedNote,
    chooseFolder,
  };
});
