<template>
  <div
    class="h-[var(--statusbar-height)] flex items-center justify-between gap-3 px-3 bg-[var(--bg-sidebar)] border-t border-[var(--separator)] text-[length:var(--text-caption-1)] text-[var(--label-2)]"
    data-glass-panel="sidebar"
  >
    <!-- Left: current note path -->
    <div class="flex items-center gap-2 min-w-0 flex-1">
      <span v-if="readerStore.currentNote" class="truncate" :title="readerStore.currentNote.path">
        {{ readerStore.currentNote.path }}
      </span>
      <span v-else class="text-[var(--label-3)]">{{ t('reader.no_file') }}</span>
    </div>

    <!-- Center: word count + streak -->
    <div class="flex items-center gap-3 text-[var(--label-2)] whitespace-nowrap">
      <span v-if="readerStore.currentNote">{{ t('reader.words', { count: wordCount }) }}</span>
      <span v-if="streakDays > 0" class="flex items-center gap-1">
        <svg width="10" height="12" viewBox="0 0 10 12" fill="var(--orange)" aria-hidden="true">
          <path d="M5 0C5 2.5 2 3.5 2 6.5A3 3 0 005 9.5 3 3 0 008 6.5C8 5 7 4 6.5 3c0 1-1 1.5-1 2.5C5.5 4 5 2 5 0z" />
        </svg>
        {{ t('status.streak_days', { count: streakDays }) }}
      </span>
    </div>

    <!-- Right: LLM status -->
    <div class="flex items-center gap-2 flex-1 justify-end whitespace-nowrap">
      <span class="flex items-center gap-1.5">
        <span class="w-1.5 h-1.5 rounded-full" :class="statusDotClass" />
        {{ statusLabel }}
      </span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useReaderStore } from '@/stores/reader';
import { useSettingsStore } from '@/stores/settings';
import { useI18n } from '@/composables/useI18n';

const readerStore = useReaderStore();
const settingsStore = useSettingsStore();
const { t } = useI18n();

const wordCount = computed(() => readerStore.wordCount);
const streakDays = computed(() => settingsStore.settings.workspace.streak_days || 0);

const statusDotClass = computed(() => {
  if (settingsStore.llmConnected) return 'bg-[var(--color-success)]';
  // Ready means "this endpoint once passed a real connection test" — never
  // inferred from the configured address alone.
  if (settingsStore.settings.llm.verified_at) return 'bg-[var(--color-warning)]';
  return 'bg-[var(--label-3)]';
});

const statusLabel = computed(() => {
  if (settingsStore.llmConnected) return t('status.llm_connected');
  if (settingsStore.settings.llm.verified_at) return t('status.llm_ready');
  return t('status.llm_not_configured');
});
</script>
