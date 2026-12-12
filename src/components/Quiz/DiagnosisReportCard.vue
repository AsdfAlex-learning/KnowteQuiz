<template>
  <div class="bg-[var(--bg-cell)] border border-[var(--separator)] rounded-[var(--radius-lg)] p-3 space-y-2.5">
    <div class="flex items-center gap-2">
      <span class="badge" :class="severityClass">
        {{ spot.severity }}
      </span>
      <span class="t-caption-1 font-medium text-[var(--accent-text)]">{{ spot.tag }}</span>
    </div>

    <MarkdownContent class="t-caption-1 text-[var(--label)] leading-relaxed" :content="spot.description" />

    <div v-if="spot.note_reference" class="bg-[var(--fill-2)] rounded-[var(--radius-sm)] px-2.5 py-1.5">
      <p class="t-caption-1 text-[var(--label-3)] italic">
        {{ spot.note_reference }}
      </p>
    </div>

    <div v-if="spot.suggestion" class="flex items-start gap-1.5">
      <span class="text-[var(--color-success)] t-caption-1 mt-0.5">&rarr;</span>
      <MarkdownContent class="t-caption-1 text-[var(--color-success)] leading-relaxed" :content="spot.suggestion" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { BlindSpot } from '@/types/diagnosis';
import MarkdownContent from '@/components/common/MarkdownContent.vue';

const props = defineProps<{
  spot: BlindSpot;
}>();

const severityClass = computed(() => {
  switch (props.spot.severity) {
    case 'high':
      return 'badge--error';
    case 'medium':
      return 'badge--warning';
    case 'low':
      return 'badge--info';
    default:
      return '';
  }
});
</script>
