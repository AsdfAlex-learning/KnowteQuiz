<template>
  <div
    class="h-screen w-screen flex flex-col text-[var(--label)] overflow-hidden bg-transparent"
    data-testid="app-shell"
  >
    <div
      v-if="settingsStore.error && !settingsStore.loaded"
      role="alert"
      class="relative z-20 flex flex-wrap items-center justify-center gap-2 bg-[var(--tint-error)] px-3 py-1.5 text-xs text-[var(--color-error)] border-b border-[var(--separator)]"
    >
      <span>{{ t('settings_page.settings_load_failed') }}</span>
      <button
        class="underline disabled:opacity-50"
        :disabled="settingsStore.loading"
        @click="settingsStore.loadSettings()"
      >
        {{ t('settings_page.reload_settings') }}
      </button>
    </div>
    <BackgroundLayer />
    <div class="relative z-10 flex flex-1 flex-col min-h-0">
      <TitleBar @open-settings="showSettings = true">
        <template #center>
          {{ readerStore.currentNote?.title || '' }}
        </template>
      </TitleBar>
      <div class="flex flex-1 overflow-hidden">
        <!-- Left panel -->
        <aside
          v-show="layoutStore.leftPanelOpen"
          class="flex-shrink-0 overflow-auto bg-[var(--bg-sidebar)]"
          :style="{ width: layoutStore.explorerWidth + 'px' }"
          data-glass-panel="sidebar"
          data-testid="explorer-panel"
        >
          <FileTree />
        </aside>
        <div v-show="layoutStore.leftPanelOpen" class="resize-handle" @mousedown="startDragLeft" />

        <!-- Center panel -->
        <main
          ref="readerMain"
          class="flex-1 min-w-[300px] overflow-auto bg-[var(--bg)]"
          data-glass-panel="content"
          data-testid="reader-panel"
          @scroll="onReaderScroll"
        >
          <ExplorationShell v-if="layoutStore.viewMode === 'exploration'" />
          <MarkdownRenderer v-else-if="readerStore.currentNote" :content="readerStore.currentNote.content" />
          <ReaderErrorState
            v-else-if="readerStore.loadError"
            :message="readerStore.loadError"
            :busy="readerStore.loading"
            @retry="retryFailedNote"
          />
          <DocumentEmptyState v-else-if="readerStore.pendingDocument" />
          <EmptyState v-else />
        </main>

        <!-- Right panel -->
        <div v-show="layoutStore.rightPanelOpen" class="resize-handle" @mousedown="startDragRight" />
        <aside
          v-show="layoutStore.rightPanelOpen"
          class="flex-shrink-0 overflow-auto bg-[var(--bg-sidebar)]"
          :style="{ width: layoutStore.readerWidth + 'px' }"
          data-glass-panel="sidebar"
          data-testid="right-panel"
        >
          <ExplorationPanel v-if="layoutStore.viewMode === 'exploration'" />
          <PanelContainer v-else />
        </aside>
      </div>
      <StatusBar />
    </div>
    <FolderPickerHost />
    <SettingsModal v-model="showSettings" />
  </div>
</template>

<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { useLayoutStore } from './stores/layout';
import { useReaderStore } from './stores/reader';
import { useExplorerStore } from './stores/explorer';
import { useSettingsStore } from './stores/settings';
import { useNavigationStore } from './stores/navigation';
import { useTheme } from './composables/useTheme';
import { useI18n } from './composables/useI18n';
import TitleBar from './components/Layout/TitleBar.vue';
import StatusBar from './components/Layout/StatusBar.vue';
import BackgroundLayer from './components/Layout/BackgroundLayer.vue';
import FileTree from './components/Explorer/FileTree.vue';
import FolderPickerHost from './components/Explorer/FolderPickerHost.vue';
import MarkdownRenderer from './components/Reader/MarkdownRenderer.vue';
import DocumentEmptyState from './components/Reader/DocumentEmptyState.vue';
import ReaderErrorState from './components/Reader/ReaderErrorState.vue';
import EmptyState from './components/Reader/EmptyState.vue';
import PanelContainer from './components/Panel/PanelContainer.vue';
import SettingsModal from './components/Panel/SettingsModal.vue';
import ExplorationShell from './components/Exploration/ExplorationShell.vue';
import ExplorationPanel from './components/Exploration/ExplorationPanel.vue';

const layoutStore = useLayoutStore();
const readerStore = useReaderStore();
const explorerStore = useExplorerStore();
const settingsStore = useSettingsStore();
const navigationStore = useNavigationStore();
const readerMain = ref<HTMLElement | null>(null);
const showSettings = ref(false);
const { t } = useI18n();

useTheme();

let pendingScrollSave: { path: string; top: number } | null = null;
let scrollSaveTimer: ReturnType<typeof setTimeout> | null = null;
let activeDragCleanup: (() => void) | null = null;

function startDragLeft(e: MouseEvent) {
  e.preventDefault();
  // Prevent duplicate listener attachment from rapid clicks
  if (activeDragCleanup) {
    activeDragCleanup();
    activeDragCleanup = null;
  }
  const startX = e.clientX;
  const startWidth = layoutStore.explorerWidth;
  function onMove(e: MouseEvent) {
    const delta = e.clientX - startX;
    layoutStore.setExplorerWidth(Math.max(150, Math.min(500, startWidth + delta)));
  }
  function onUp() {
    document.removeEventListener('mousemove', onMove);
    document.removeEventListener('mouseup', onUp);
    activeDragCleanup = null;
    layoutStore.persistLayout();
  }
  activeDragCleanup = () => {
    document.removeEventListener('mousemove', onMove);
    document.removeEventListener('mouseup', onUp);
  };
  document.addEventListener('mousemove', onMove);
  document.addEventListener('mouseup', onUp);
}

function startDragRight(e: MouseEvent) {
  e.preventDefault();
  // Prevent duplicate listener attachment from rapid clicks
  if (activeDragCleanup) {
    activeDragCleanup();
    activeDragCleanup = null;
  }
  const startX = e.clientX;
  const startWidth = layoutStore.readerWidth;
  function onMove(e: MouseEvent) {
    const delta = startX - e.clientX;
    layoutStore.setReaderWidth(Math.max(200, Math.min(600, startWidth + delta)));
  }
  function onUp() {
    document.removeEventListener('mousemove', onMove);
    document.removeEventListener('mouseup', onUp);
    activeDragCleanup = null;
    layoutStore.persistLayout();
  }
  activeDragCleanup = () => {
    document.removeEventListener('mousemove', onMove);
    document.removeEventListener('mouseup', onUp);
  };
  document.addEventListener('mousemove', onMove);
  document.addEventListener('mouseup', onUp);
}

function onKeyDown(e: KeyboardEvent) {
  if (e.ctrlKey && e.key === 'b') {
    e.preventDefault();
    if (e.shiftKey) {
      layoutStore.toggleRightPanel();
    } else {
      layoutStore.toggleLeftPanel();
    }
  }
}

function retryFailedNote() {
  const path = readerStore.failedPath;
  if (!path) return;
  void navigationStore.openNote(path);
}

function onReaderScroll() {
  const path = readerStore.currentNote?.path;
  const top = readerMain.value?.scrollTop ?? 0;
  if (!path) return;
  // Loading swaps the article for a spinner, which collapses the scroll
  // container and fires a scrollTop=0 event while `currentNote` still points at
  // the note being left. Persisting that would wipe its stored position.
  if (readerStore.loading) return;

  readerStore.scrollTop = top;
  pendingScrollSave = { path, top };
  if (scrollSaveTimer) clearTimeout(scrollSaveTimer);
  scrollSaveTimer = setTimeout(() => {
    void flushReaderScrollSave();
  }, 500);
}

async function flushReaderScrollSave() {
  if (scrollSaveTimer) {
    clearTimeout(scrollSaveTimer);
    scrollSaveTimer = null;
  }
  const pending = pendingScrollSave;
  pendingScrollSave = null;
  if (!pending) return;

  await readerStore.saveScrollPosition(pending.path, pending.top);
}

async function restoreReaderScroll() {
  await nextTick();
  requestAnimationFrame(() => {
    if (readerMain.value) {
      readerMain.value.scrollTop = readerStore.scrollTop;
    }
  });
}

watch(
  () => readerStore.currentNote?.path,
  (path) => {
    if (path) {
      void restoreReaderScroll();
    }
  }
);

onMounted(async () => {
  layoutStore.loadLayout();
  await settingsStore.loadSettings();
  await explorerStore.restoreWorkspace();
  await navigationStore.restoreSelectedNote();
  document.addEventListener('keydown', onKeyDown);
});

onUnmounted(() => {
  if (activeDragCleanup) {
    activeDragCleanup();
    activeDragCleanup = null;
  }
  document.removeEventListener('keydown', onKeyDown);
  void flushReaderScrollSave();
});
</script>
