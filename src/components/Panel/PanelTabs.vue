<template>
  <div class="flex items-center border-b border-[var(--border-default)]">
    <button
      v-for="tab in tabs"
      :key="tab.key"
      class="flex-1 px-3 py-2.5 text-sm font-medium transition-all duration-[var(--transition-base)] relative"
      :class="
        modelValue === tab.key
          ? 'text-[var(--accent-purple)]'
          : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
      "
      :data-testid="'tab-' + tab.key"
      @click="$emit('update:modelValue', tab.key)"
    >
      {{ tab.label }}
      <span
        v-if="modelValue === tab.key"
        class="absolute bottom-0 left-2 right-2 h-0.5 bg-[var(--accent-purple)] rounded-full"
      />
    </button>

    <!-- Settings button -->
    <button
      class="px-3 py-2.5 text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors"
      :title="t('panel.settings')"
      @click="$emit('openSettings')"
    >
      <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5">
        <path d="M8 10a2 2 0 100-4 2 2 0 000 4z" />
        <path
          d="M13.5 8c0-.3-.1-.5-.2-.7l1-1.7-1.7-1-1 1a5.3 5.3 0 00-1.1-.6L10.3 3H7.4l-.4 1.7a5.3 5.3 0 00-1.1.6l-1-1-1.7 1 1 1.7c-.1.2-.2.4-.2.7s.1.5.2.7l-1 1.7 1.7 1 1-1c.3.2.7.4 1.1.6l.4 1.7h2.9l.4-1.7c.4-.2.8-.4 1.1-.6l1 1 1.7-1-1-1.7c.1-.2.2-.5.2-.7z"
        />
      </svg>
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from '@/composables/useI18n';

export type PanelTab = 'quiz' | 'mistakes' | 'llm';

interface TabDef {
  key: PanelTab;
  label: string;
}

defineProps<{
  modelValue: PanelTab;
}>();

defineEmits<{
  'update:modelValue': [value: PanelTab];
  openSettings: [];
}>();

const { t } = useI18n();

const tabs = computed<TabDef[]>(() => [
  { key: 'quiz', label: t('panel.quiz') },
  { key: 'mistakes', label: t('panel.mistakes') },
  { key: 'llm', label: t('panel.llm_runs') },
]);
</script>
