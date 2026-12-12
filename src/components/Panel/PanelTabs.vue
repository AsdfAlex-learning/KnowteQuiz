<template>
  <div class="flex items-center gap-2 px-3 py-2 border-b border-[var(--separator)]">
    <div class="segmented flex-1" role="tablist">
      <button
        v-for="tab in tabs"
        :key="tab.key"
        role="tab"
        class="flex-1"
        :aria-pressed="modelValue === tab.key"
        :aria-selected="modelValue === tab.key"
        :data-testid="'tab-' + tab.key"
        @click="$emit('update:modelValue', tab.key)"
      >
        {{ tab.label }}
      </button>
    </div>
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
}>();

const { t } = useI18n();

const tabs = computed<TabDef[]>(() => [
  { key: 'quiz', label: t('panel.quiz') },
  { key: 'mistakes', label: t('panel.mistakes') },
  { key: 'llm', label: t('panel.llm_runs') },
]);
</script>
