<template>
  <div
    class="h-[var(--titlebar-height)] flex items-center justify-between gap-3 px-3 bg-[var(--bg-sidebar)] border-b border-[var(--separator)] select-none"
    data-tauri-drag-region
    data-glass-panel="sidebar"
  >
    <!-- Left: window controls (Tauri) or app identity (web) -->
    <div class="flex items-center gap-2 min-w-0 flex-1" data-tauri-drag-region>
      <template v-if="tauriAvailable">
        <div class="flex items-center gap-2 pr-2" data-tauri-drag-region>
          <button class="traffic-light traffic-light--close" :title="t('common.close')" @click="closeWindow">
            <svg width="6" height="6" viewBox="0 0 6 6" stroke="currentColor" stroke-width="1.2" fill="none">
              <path d="M1 1l4 4M5 1L1 5" />
            </svg>
          </button>
          <button class="traffic-light traffic-light--minimize" :title="t('titlebar.minimize')" @click="minimize">
            <svg width="6" height="6" viewBox="0 0 6 6" stroke="currentColor" stroke-width="1.2" fill="none">
              <path d="M1 3h4" />
            </svg>
          </button>
          <button class="traffic-light traffic-light--maximize" :title="t('titlebar.maximize')" @click="toggleMaximize">
            <svg width="6" height="6" viewBox="0 0 6 6" stroke="currentColor" stroke-width="1" fill="none">
              <path d="M1.5 1.5h3v3h-3z" />
            </svg>
          </button>
        </div>
      </template>
      <template v-else>
        <div
          class="w-[18px] h-[18px] rounded-[5px] bg-[var(--accent-fill)] flex items-center justify-center flex-shrink-0"
        >
          <svg width="11" height="11" viewBox="0 0 12 12" fill="none">
            <path
              d="M2 3h3v3H2V3zm5 0h3v3H7V3zM2 8h3v3H2V8zm5 1.5A1.5 1.5 0 017 11a1.5 1.5 0 01-1.5-1.5A1.5 1.5 0 017 8a1.5 1.5 0 011.5 1.5z"
              fill="var(--accent-on)"
            />
          </svg>
        </div>
        <span class="t-footnote font-semibold text-[var(--label)] truncate" data-tauri-drag-region> KnowteQuiz </span>
      </template>
    </div>

    <!-- Center: document title, macOS window-title style -->
    <div class="flex-1 text-center t-footnote font-semibold text-[var(--label)] truncate px-2" data-tauri-drag-region>
      <slot name="center">KnowteQuiz</slot>
    </div>

    <!-- Right: panel toggles -->
    <div class="flex items-center gap-1 flex-1 justify-end">
      <button
        class="btn btn--icon"
        :class="{ 'text-[var(--accent-text)]': layoutStore.leftPanelOpen }"
        :aria-pressed="layoutStore.leftPanelOpen"
        :title="t('titlebar.toggle_explorer')"
        @click="layoutStore.toggleLeftPanel()"
      >
        <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5">
          <rect x="2" y="2" width="4" height="12" rx="1" />
          <rect x="8" y="2" width="6" height="12" rx="1" />
        </svg>
      </button>
      <button
        class="btn btn--icon"
        :class="{ 'text-[var(--accent-text)]': layoutStore.rightPanelOpen }"
        :aria-pressed="layoutStore.rightPanelOpen"
        :title="t('titlebar.toggle_panel')"
        @click="layoutStore.toggleRightPanel()"
      >
        <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5">
          <rect x="10" y="2" width="4" height="12" rx="1" />
          <rect x="2" y="2" width="6" height="12" rx="1" />
        </svg>
      </button>
      <button
        class="btn btn--icon"
        :title="t('panel.settings')"
        :aria-label="t('panel.settings')"
        data-testid="open-settings"
        @click="$emit('openSettings')"
      >
        <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5">
          <path d="M8 10a2 2 0 100-4 2 2 0 000 4z" />
          <path
            d="M13.5 8c0-.3-.1-.5-.2-.7l1-1.7-1.7-1-1 1a5.3 5.3 0 00-1.1-.6L10.3 3H7.4l-.4 1.7a5.3 5.3 0 00-1.1.6l-1-1-1.7 1 1 1.7c-.1.2-.2.4-.2.7s.1.5.2.7l-1 1.7 1.7 1 1-1c.3.2.7.4 1.1.6l.4 1.7h2.9l.4-1.7c.4-.2.8-.4 1.1-.6l1 1 1.7-1-1-1.7c.1-.2.2-.5.2-.7z"
          />
        </svg>
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useLayoutStore } from '@/stores/layout';
import { isTauri } from '@/services/tauri';
import { useI18n } from '@/composables/useI18n';

const layoutStore = useLayoutStore();
const { t } = useI18n();

defineEmits<{
  openSettings: [];
}>();

const tauriAvailable = computed(() => isTauri());

function minimize() {
  if (tauriAvailable.value) {
    import('@tauri-apps/api/webviewWindow').then(({ getCurrentWebviewWindow }) => {
      getCurrentWebviewWindow().minimize();
    });
  }
}

function toggleMaximize() {
  if (tauriAvailable.value) {
    import('@tauri-apps/api/webviewWindow').then(({ getCurrentWebviewWindow }) => {
      getCurrentWebviewWindow().toggleMaximize();
    });
  }
}

function closeWindow() {
  if (tauriAvailable.value) {
    import('@tauri-apps/api/webviewWindow').then(({ getCurrentWebviewWindow }) => {
      getCurrentWebviewWindow().close();
    });
  }
}
</script>

<style scoped>
.traffic-light {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  border: 0.5px solid rgba(0, 0, 0, 0.12);
  display: flex;
  align-items: center;
  justify-content: center;
  color: rgba(0, 0, 0, 0.55);
  flex-shrink: 0;
}
.traffic-light svg {
  opacity: 0;
  transition: opacity 120ms ease-out;
}
.traffic-light:hover svg,
.traffic-light:focus-visible svg {
  opacity: 1;
}
.traffic-light--close {
  background: #ff5f57;
}
.traffic-light--minimize {
  background: #febc2e;
}
.traffic-light--maximize {
  background: #28c840;
}
</style>
