<template>
  <div
    class="rounded-[var(--radius-md)] border border-[var(--separator)] bg-[var(--bg-cell)] p-3 space-y-2"
    data-testid="viz-stepper"
  >
    <div class="flex items-center justify-between gap-2">
      <p v-if="spec.title" class="t-caption-1 font-medium text-[var(--label)]">{{ spec.title }}</p>
      <span class="t-caption-2 text-[var(--label-3)] tabular-nums" data-testid="viz-step-count">
        {{ t('whiteboard.step_of', { current: index + 1, total: steps.length }) }}
      </span>
    </div>

    <div class="min-h-[48px]" data-testid="viz-step-body">
      <p v-if="currentStep?.title" class="t-caption-1 font-medium text-[var(--label-2)] mb-1">
        {{ currentStep.title }}
      </p>
      <MarkdownContent class="t-footnote text-[var(--label)] leading-relaxed" :content="currentStep?.md ?? ''" />
    </div>

    <div class="flex items-center gap-2">
      <button class="btn btn--secondary btn--sm" data-testid="viz-step-prev" :disabled="index === 0" @click="index--">
        {{ t('whiteboard.prev_step') }}
      </button>
      <button
        class="btn btn--secondary btn--sm"
        data-testid="viz-step-next"
        :disabled="index >= steps.length - 1"
        @click="index++"
      >
        {{ t('whiteboard.next_step') }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from '@/composables/useI18n';
import type { StepperSpec } from '@/types/whiteboard';
import MarkdownContent from '@/components/common/MarkdownContent.vue';

const props = defineProps<{
  spec: StepperSpec;
}>();

const { t } = useI18n();

const steps = computed(() => props.spec.steps ?? []);
const index = ref(0);

const currentStep = computed(() => steps.value[index.value] ?? null);

// A new spec (new turn, replay cursor move) restarts the walkthrough.
watch(
  () => props.spec,
  () => {
    index.value = 0;
  },
  { deep: true }
);
</script>
