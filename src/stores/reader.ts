import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import type { NoteContent } from '../types/note';
import { readNote } from '../services/note';
import { getSettings } from '../services/settings';
import { useSettingsStore } from './settings';

export const useReaderStore = defineStore('reader', () => {
  const currentNote = ref<NoteContent | null>(null);
  /** Path of a selected document (PDF/DOCX/PPTX/HTML) awaiting conversion. */
  const pendingDocument = ref<string | null>(null);
  const loading = ref(false);
  const error = ref<string | null>(null);
  /** Failure of the last `loadNote`, kept apart from transient save errors. */
  const loadError = ref<string | null>(null);
  /** Path whose read failed, so the reader can offer a retry for it. */
  const failedPath = ref<string | null>(null);
  const scrollTop = ref(0);
  let activeLoadId = 0;

  const isLoading = computed(() => loading.value);
  const wordCount = computed(() => {
    if (!currentNote.value) return 0;
    return currentNote.value.content.split(/\s+/).length;
  });

  async function loadNote(path: string): Promise<boolean> {
    const loadId = ++activeLoadId;
    loading.value = true;
    error.value = null;
    try {
      const note = await readNote(path);
      if (loadId !== activeLoadId) return false;
      try {
        const settings = await getSettings();
        if (loadId !== activeLoadId) return false;
        scrollTop.value = settings.workspace.scroll_positions?.[path] ?? 0;
      } catch {
        if (loadId !== activeLoadId) return false;
        scrollTop.value = 0;
      }
      currentNote.value = note;
      pendingDocument.value = null;
      loadError.value = null;
      failedPath.value = null;
      return true;
    } catch (e) {
      if (loadId !== activeLoadId) return false;
      error.value = String(e);
      loadError.value = String(e);
      failedPath.value = path;
      currentNote.value = null;
      scrollTop.value = 0;
      return false;
    } finally {
      if (loadId === activeLoadId) {
        loading.value = false;
      }
    }
  }

  async function saveScrollPosition(path: string, top: number) {
    try {
      await useSettingsStore().queueUpdate((s) => {
        s.workspace.scroll_positions = {
          ...(s.workspace.scroll_positions ?? {}),
          [path]: Math.max(0, Math.round(top)),
        };
      });
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e);
    }
  }

  function clearNote() {
    activeLoadId += 1;
    currentNote.value = null;
    pendingDocument.value = null;
    scrollTop.value = 0;
    loading.value = false;
    loadError.value = null;
    failedPath.value = null;
  }

  /// Select a document (PDF/DOCX/PPTX/HTML) instead of a note. The reader shows
  /// a conversion prompt for it rather than trying to render it as Markdown.
  function openDocumentPath(path: string) {
    activeLoadId += 1;
    currentNote.value = null;
    pendingDocument.value = path;
    scrollTop.value = 0;
    loading.value = false;
    error.value = null;
    loadError.value = null;
    failedPath.value = null;
  }

  return {
    currentNote,
    pendingDocument,
    loading,
    isLoading,
    error,
    loadError,
    failedPath,
    wordCount,
    scrollTop,
    loadNote,
    openDocumentPath,
    saveScrollPosition,
    clearNote,
  };
});
