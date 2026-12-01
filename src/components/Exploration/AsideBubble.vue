<template>
  <div
    class="rounded-[var(--radius-md)] border border-dashed border-[var(--border-default)] bg-[var(--bg-base)] px-3 py-2 space-y-1.5"
  >
    <p class="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-faint)]">
      {{ t('exploration.aside_label') }}
    </p>
    <p class="text-[length:var(--text-xs)] text-[var(--text-secondary)]">{{ aside.question }}</p>
    <MarkdownContent
      class="text-[length:var(--text-sm)] text-[var(--text-primary)] leading-relaxed"
      :content="aside.answer_md"
    />
  </div>
</template>

<script setup lang="ts">
import { useI18n } from '@/composables/useI18n';
import MarkdownContent from '@/components/common/MarkdownContent.vue';
import type { AsideTurn } from '@/types/exploration';

defineProps<{
  aside: AsideTurn;
}>();

const { t } = useI18n();
</script>
