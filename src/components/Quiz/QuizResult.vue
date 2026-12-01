<template>
  <div class="space-y-5">
    <!-- Score display -->
    <div class="text-center py-4">
      <div class="text-4xl font-bold" :class="scoreColor" data-testid="quiz-score">
        {{ correctCount }} / {{ total }}
      </div>
      <p class="text-xs text-[var(--text-muted)] mt-1">{{ t('quiz.score') }}: {{ Math.round(scorePercent) }}%</p>
    </div>

    <!-- Question review -->
    <div class="space-y-3">
      <h3 class="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">{{ t('quiz.review') }}</h3>
      <div v-for="q in questions" :key="q.id" class="bg-[var(--bg-elevated)] rounded-lg p-3 space-y-2 card-hover">
        <div class="flex items-start gap-2">
          <span
            class="shrink-0 w-5 h-5 rounded-full flex items-center justify-center text-[10px] font-bold mt-0.5"
            :class="
              isCorrect(q)
                ? 'bg-[var(--accent-green)] text-[var(--bg-base)]'
                : 'bg-[var(--color-error)] text-[var(--bg-base)]'
            "
          >
            {{ isCorrect(q) ? '\u2713' : '\u2717' }}
          </span>
          <div class="flex-1 min-w-0">
            <MarkdownContent class="text-sm text-[var(--text-primary)] leading-snug" :content="q.question" />
            <div class="mt-1.5 flex items-center gap-3 text-xs">
              <span class="text-[var(--color-error)] flex items-start gap-1">
                {{ t('quiz.wrong') }}:
                <MarkdownContent class="inline-block" :content="formatUserAnswer(answers.get(q.id))" />
              </span>
              <span class="text-[var(--accent-green)] flex items-start gap-1">
                {{ t('quiz.correct') }}:
                <MarkdownContent class="inline-block" :content="q.answer" />
              </span>
            </div>
            <MarkdownContent
              v-if="!isCorrect(q) && q.explanation"
              class="text-xs text-[var(--text-muted)] mt-1 leading-relaxed"
              :content="q.explanation"
            />
          </div>
        </div>

        <!-- Save mistake button for wrong answers -->
        <button
          v-if="!isCorrect(q) && !mistakeStore.isSaved(q.id)"
          class="text-[11px] text-[var(--accent-purple)] hover:text-[var(--accent-lavender)] transition-colors disabled:cursor-wait disabled:text-[var(--text-muted)]"
          :disabled="mistakeStore.isSaving(q.id)"
          data-testid="save-mistake"
          @click="handleSaveMistake(q)"
        >
          {{ mistakeStore.isSaving(q.id) ? '...' : t('quiz.save_mistake') }}
        </button>
        <span v-else-if="!isCorrect(q) && mistakeStore.isSaved(q.id)" class="text-[11px] text-[var(--accent-green)]">
          {{ t('quiz.saved') }} &#10003;
        </span>
        <p v-if="mistakeStore.errorFor(q.id)" class="text-[11px] text-[var(--color-error)]">
          {{ mistakeStore.errorFor(q.id) }}
        </p>
      </div>
    </div>

    <!-- Actions -->
    <div class="space-y-2">
      <button
        v-if="wrongCount > 0"
        class="w-full py-2.5 rounded-md text-sm font-semibold bg-[var(--accent-purple)] text-[var(--bg-base)] hover:bg-[var(--accent-lavender)] transition-colors btn-press"
        @click="$emit('retryWrong')"
      >
        {{ t('quiz.retry_wrong') }} ({{ wrongCount }})
      </button>
      <button
        class="w-full py-2.5 rounded-md text-sm font-semibold bg-[var(--bg-elevated)] text-[var(--text-primary)] hover:bg-[var(--bg-active)] transition-colors btn-press"
        @click="$emit('newQuiz')"
      >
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
  if (scorePercent.value >= 80) return 'text-[var(--accent-green)]';
  if (scorePercent.value >= 50) return 'text-[var(--color-warning)]';
  return 'text-[var(--color-error)]';
});

function isCorrect(q: QuizQuestion): boolean {
  return isQuizAnswerCorrect(q, answers.value.get(q.id));
}

function formatUserAnswer(answer: string | undefined): string {
  if (!answer) return '\u2014';
  return answer;
}

async function handleSaveMistake(q: QuizQuestion) {
  const userAnswer = answers.value.get(q.id) || '';
  const notePath = quizStore.activeNotePath || explorerStore.selectedPath || '';
  const noteTitle = quizStore.activeNoteTitle || readerStore.currentNote?.title || '';
  const questionReasoning =
    props.mode === 'advanced' ? (quizStore.advancedReasoningFor(q.id) ?? props.reasoning) : props.reasoning;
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
