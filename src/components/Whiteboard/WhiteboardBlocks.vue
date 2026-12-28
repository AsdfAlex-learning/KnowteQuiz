<template>
  <div class="space-y-2" data-testid="whiteboard-blocks">
    <template v-for="(block, i) in blocks" :key="blockKey(block, i)">
      <MarkdownContent
        v-if="block.type === 'markdown'"
        class="t-footnote text-[var(--label)] leading-relaxed"
        :content="block.md"
      />
      <template v-else-if="block.type === 'viz'">
        <FunctionPlot v-if="isFunctionPlot(block.viz)" :spec="block.viz" />
        <Stepper v-else-if="isStepper(block.viz)" :spec="block.viz" />
        <p v-else class="t-caption-1 text-[var(--label-3)]" data-testid="viz-unsupported">
          {{ t('whiteboard.unsupported') }}
        </p>
      </template>
    </template>
  </div>
</template>

<script setup lang="ts">
import { useI18n } from '@/composables/useI18n';
import { isFunctionPlot, isStepper, type WhiteboardBlock } from '@/types/whiteboard';
import MarkdownContent from '@/components/common/MarkdownContent.vue';
import FunctionPlot from './viz/FunctionPlot.vue';
import Stepper from './viz/Stepper.vue';

defineProps<{
  blocks: WhiteboardBlock[];
}>();

const { t } = useI18n();

/** Stable keys so unrelated re-renders never remount a viz block and wipe the
 * learner's interaction state (parameter positions, current step). */
function blockKey(block: WhiteboardBlock, index: number): string {
  if (block.type === 'markdown') return `md-${index}-${block.md.length}`;
  return `viz-${index}-${block.viz.kind}-${block.viz.title ?? ''}`;
}
</script>
