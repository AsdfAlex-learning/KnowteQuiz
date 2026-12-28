<template>
  <div class="space-y-2.5" data-testid="exploration-turn">
    <div class="space-y-1">
      <p class="t-caption-2 font-semibold text-[var(--label-3)]">
        {{ conceptTitle }}
      </p>
      <MarkdownContent
        class="t-footnote text-[var(--label)] leading-relaxed"
        :content="group.question.prompt_md"
        data-testid="exploration-turn-question"
      />
    </div>

    <div v-if="group.answer" class="flex justify-end">
      <p
        class="max-w-[85%] rounded-[var(--radius-lg)] bg-[var(--accent-soft)] px-3 py-2 t-footnote text-[var(--label)] whitespace-pre-wrap"
      >
        {{ group.answer }}
      </p>
    </div>

    <div
      v-if="group.result"
      class="rounded-[var(--radius-md)] border border-[var(--separator)] bg-[var(--bg-cell)] px-3 py-2 space-y-1.5"
    >
      <span class="badge" :class="verdictClass">
        {{ verdictLabel }}
      </span>
      <p v-if="group.result.hint" class="t-caption-1 text-[var(--color-warning)]">
        <span class="font-medium">{{ t('exploration.hint_label') }}:</span>
        {{ group.result.hint }}
      </p>
      <MarkdownContent
        v-if="group.result.feedback_md"
        class="t-footnote text-[var(--label-2)] leading-relaxed"
        :content="group.result.feedback_md"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from '@/composables/useI18n';
import MarkdownContent from '@/components/common/MarkdownContent.vue';
import type { TurnGroup } from '@/types/exploration';

const props = defineProps<{
  group: TurnGroup;
  conceptTitle: string;
}>();

const { t } = useI18n();

const verdictLabel = computed(() => {
  switch (props.group.result?.verdict) {
    case 'correct':
      return t('exploration.verdict_correct');
    case 'partial':
      return t('exploration.verdict_partial');
    case 'wrong':
      return t('exploration.verdict_wrong');
    default:
      return t('exploration.verdict_unknown');
  }
});

const verdictClass = computed(() => {
  switch (props.group.result?.verdict) {
    case 'correct':
      return 'badge--success';
    case 'partial':
      return 'badge--warning';
    case 'wrong':
      return 'badge--error';
    default:
      return 'bg-[var(--bg-active)] text-[var(--label-2)]';
  }
});
</script>
