<template>
  <div class="rounded-[var(--radius-md)] border border-[var(--separator)] bg-[var(--fill-2)] px-3 py-2 space-y-1.5">
    <p class="t-caption-2 font-semibold text-[var(--label-3)]">
      {{ t('exploration.aside_label') }}
    </p>
    <p class="t-caption-1 text-[var(--label-2)]">{{ aside.question }}</p>
    <MarkdownContent class="t-footnote text-[var(--label)] leading-relaxed" :content="aside.answer_md" />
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
