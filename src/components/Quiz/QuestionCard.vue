<template>
  <div class="space-y-4">
    <!-- Progress bar -->
    <div class="flex items-center gap-3">
      <div class="flex-1 h-1 bg-[var(--fill-2)] rounded-full overflow-hidden">
        <div
          class="h-full bg-[var(--accent)] rounded-full transition-all duration-500 ease-out"
          :style="{ width: progressPercent + '%' }"
        />
      </div>
      <span class="t-caption-1 text-[var(--label-3)] tabular-nums shrink-0">
        {{ currentIndex + 1 }} / {{ total }}
      </span>
    </div>

    <!-- Question type badge -->
    <span class="badge" :class="typeBadgeClass">
      {{ translateEnum('enums.question_type', question.question_type) }}
    </span>

    <!-- Question text -->
    <h2 class="t-subhead font-semibold text-[var(--label)] leading-relaxed" data-testid="question-text">
      <MarkdownContent :content="question.question" />
    </h2>

    <!-- Options (for choice questions) -->
    <div v-if="question.options.length > 0" class="space-y-2" data-testid="question-options">
      <OptionCard
        v-for="(opt, i) in question.options"
        :key="i"
        :letter="String.fromCharCode(65 + i)"
        :text="optionText(opt)"
        :state="getOptionState(i)"
        :disabled="submitted"
        :data-testid="'option-' + i"
        @select="$emit('selectOption', i)"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { QuizQuestion } from '@/types/quiz';
import OptionCard from './OptionCard.vue';
import MarkdownContent from '@/components/common/MarkdownContent.vue';
import type { OptionState } from './OptionCard.vue';
import { correctChoiceLetters } from '@/utils/answer';
import { translateEnum } from '@/utils/i18n';

const props = defineProps<{
  question: QuizQuestion;
  currentIndex: number;
  total: number;
  selectedOptions: number[];
  submitted: boolean;
}>();

defineEmits<{
  selectOption: [index: number];
}>();

const progressPercent = computed(() => (props.total > 0 ? ((props.currentIndex + 1) / props.total) * 100 : 0));

const typeBadgeClass = computed(() => {
  switch (props.question.question_type) {
    case 'single':
      return 'badge--info';
    case 'multiple':
      return 'text-[var(--accent-text)]';
    case 'short':
      return 'badge--success';
    default:
      return '';
  }
});

function getOptionState(index: number): OptionState {
  if (!props.submitted) {
    return props.selectedOptions.includes(index) ? 'selected' : 'default';
  }
  const letter = String.fromCharCode(65 + index);
  const isCorrect = correctChoiceLetters(props.question).includes(letter);

  if (isCorrect) return 'correct';
  if (props.selectedOptions.includes(index)) return 'incorrect';
  return 'default';
}

function optionText(option: string): string {
  return option.trim().replace(/^[A-Z]\s*[.)\]:\uFF1A\u3001]\s*/i, '');
}
</script>
