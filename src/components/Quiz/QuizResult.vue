<template>
  <div class="space-y-5">
    <!-- Score display -->
    <div class="text-center py-4">
      <div class="t-large-title tabular-nums" :class="scoreColor" data-testid="quiz-score">
        {{ correctCount }} / {{ total }}
      </div>
      <p class="t-caption-1 text-[var(--label-2)] mt-1">{{ t('quiz.score') }}: {{ Math.round(scorePercent) }}%</p>
    </div>

    <!-- Question review -->
    <div class="space-y-3">
      <h3 class="t-caption-1 font-semibold text-[var(--label-2)]">{{ t('quiz.review') }}</h3>
      <div
        v-for="q in questions"
        :key="q.id"
        class="bg-[var(--bg-cell)] border border-[var(--separator)] rounded-[var(--radius-lg)] p-3 space-y-2"
      >
        <div class="flex items-start gap-2">
          <span
            class="shrink-0 w-5 h-5 rounded-full flex items-center justify-center text-[10px] font-bold mt-0.5"
            :class="isCorrect(q) ? 'bg-[var(--color-success)] text-white' : 'bg-[var(--color-error)] text-white'"
          >
            {{ isCorrect(q) ? '\u2713' : '\u2717' }}
          </span>
          <div class="flex-1 min-w-0">
            <MarkdownContent class="t-footnote text-[var(--label)] leading-snug" :content="q.question" />
            <div class="mt-1.5 flex items-center gap-3 t-caption-1">
              <span
                class="flex items-start gap-1"
                :class="isCorrect(q) ? 'text-[var(--color-success)]' : 'text-[var(--color-error)]'"
              >
                {{ t('quiz.your_answer') }}:
                <MarkdownContent class="inline-block" :content="formatUserAnswer(answers.get(q.id))" />
              </span>
              <span class="text-[var(--color-success)] flex items-start gap-1">
                {{ t('quiz.correct') }}:
                <MarkdownContent class="inline-block" :content="q.answer" />
              </span>
            </div>
            <MarkdownContent
              v-if="q.explanation"
              class="t-caption-1 text-[var(--label-2)] mt-1 leading-relaxed"
              :content="q.explanation"
            />
            <p
              v-if="quizStore.advancedReasoningFor(q.id)"
              class="t-caption-1 text-[var(--label-2)] mt-1 italic whitespace-pre-wrap"
            >
              {{ t('quiz.your_reasoning') }}: {{ quizStore.advancedReasoningFor(q.id) }}
            </p>
          </div>
        </div>

        <!-- Any answered question can be added to the mistake book manually,
             not only automatically graded wrong ones. -->
        <button
          v-if="!mistakeStore.isSaved(q.id)"
          class="text-[length:var(--text-caption-1)] text-[var(--accent-text)] hover:underline disabled:cursor-wait disabled:text-[var(--label-3)]"
          :disabled="mistakeStore.isSaving(q.id)"
          data-testid="save-mistake"
          @click="handleSaveMistake(q)"
        >
          {{ mistakeStore.isSaving(q.id) ? '...' : t('quiz.save_mistake') }}
        </button>
        <span v-else class="text-[length:var(--text-caption-1)] text-[var(--color-success)]">
          {{ t('quiz.saved') }} &#10003;
        </span>
        <button
          v-if="canSelfGrade(q)"
          class="text-[length:var(--text-caption-1)] text-[var(--accent-text)] hover:underline"
          data-testid="mark-correct"
          @click="quizStore.setOverride(q.id, !quizStore.isOverridden(q.id))"
        >
          {{ quizStore.isOverridden(q.id) ? t('quiz.undo_mark_correct') : t('quiz.mark_correct') }}
        </button>
        <p
          v-if="mistakeStore.errorFor(q.id)"
          role="alert"
          class="text-[length:var(--text-caption-1)] text-[var(--color-error)]"
        >
          {{ mistakeStore.errorFor(q.id) }}
        </p>
      </div>
    </div>

    <!-- Actions -->
    <div class="space-y-2">
      <button v-if="wrongCount > 0" class="btn btn--prominent btn--block" @click="$emit('retryWrong')">
        {{ t('quiz.retry_wrong') }} ({{ wrongCount }})
      </button>
      <button class="btn btn--secondary btn--block" @click="$emit('newQuiz')">
        {{ t('quiz.retry') }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useQuizStore } from '@/stores/quiz';
import { useExplorerStore } from '@/stores/explorer';
import { useReaderStore } from '@/stores/reader';
import { useMistakeStore } from '@/stores/mistakes';
import { useI18n } from '@/composables/useI18n';
import MarkdownContent from '@/components/common/MarkdownContent.vue';
import { isQuizAnswerCorrect } from '@/utils/answer';
import { createLocalId } from '@/utils/id';
import type { QuizQuestion } from '@/types/quiz';
import type { DiagnosisReport } from '@/types/diagnosis';
import type { QuizMode } from '@/stores/quiz';
import type { DiagnosisContext, MistakeEntry } from '@/types/mistake';

const { t } = useI18n();

const props = defineProps<{
  mode: QuizMode;
  reasoning: string;
  diagnosisReport: DiagnosisReport | null;
}>();

defineEmits<{
  newQuiz: [];
  retryWrong: [];
}>();

const quizStore = useQuizStore();
const explorerStore = useExplorerStore();
const readerStore = useReaderStore();
const mistakeStore = useMistakeStore();

const questions = computed(() => quizStore.questions);
const answers = computed(() => quizStore.userAnswers);
const total = computed(() => questions.value.length);

const correctCount = computed(() => questions.value.filter((q) => isCorrect(q)).length);
const wrongCount = computed(() => total.value - correctCount.value);

const scorePercent = computed(() => (total.value > 0 ? (correctCount.value / total.value) * 100 : 0));

const scoreColor = computed(() => {
  if (scorePercent.value >= 80) return 'text-[var(--color-success)]';
  if (scorePercent.value >= 50) return 'text-[var(--color-warning)]';
  return 'text-[var(--color-error)]';
});

function isCorrect(q: QuizQuestion): boolean {
  return quizStore.isQuestionCorrect(q);
}

// Free-text answers can only be compared by exact match, so the learner gets
// the final say over a verdict the app cannot judge reliably.
function canSelfGrade(q: QuizQuestion): boolean {
  return q.question_type === 'short' && !!answers.value.get(q.id) && !isQuizAnswerCorrect(q, answers.value.get(q.id));
}

function formatUserAnswer(answer: string | undefined): string {
  if (!answer) return '\u2014';
  return answer;
}

async function handleSaveMistake(q: QuizQuestion) {
  const userAnswer = answers.value.get(q.id) || '';
  const notePath = quizStore.activeNotePath || explorerStore.selectedPath || '';
  const noteTitle = quizStore.activeNoteTitle || readerStore.currentNote?.title || '';
  const questionReasoning = quizStore.advancedReasoningFor(q.id) ?? props.reasoning;
  const questionDiagnosis = diagnosisFor(q.id);

  const entry: MistakeEntry = {
    id: createLocalId('mistake'),
    note_path: notePath,
    note_title: noteTitle,
    question: q.question,
    user_answer: userAnswer,
    correct_answer: q.answer,
    explanation: q.explanation,
    mode: props.mode,
    user_reasoning: questionReasoning || undefined,
    diagnosis: questionDiagnosis,
    created_at: new Date().toISOString(),
    review_count: 0,
    ease_factor: 2.5,
    interval_days: 0,
  };

  await mistakeStore.saveEntry(q.id, entry);
}

function diagnosisFor(questionId: string): DiagnosisContext | undefined {
  if (props.mode !== 'advanced') return undefined;
  return (
    quizStore.diagnosisContextFor(questionId) ??
    (props.diagnosisReport
      ? {
          rounds: 1,
          conversation: [],
          final_report: props.diagnosisReport,
        }
      : undefined)
  );
}
</script>
