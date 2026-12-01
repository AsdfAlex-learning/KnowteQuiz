<template>
  <div class="h-full flex flex-col">
    <div
      v-if="quizStore.hasSession && quizStore.error"
      class="mx-4 mt-4 rounded-md border border-[var(--color-error)]/40 bg-[var(--color-error)]/10 p-3"
    >
      <p class="text-xs font-medium text-[var(--color-error)]">{{ t('common.error') }}</p>
      <p class="mt-1 text-xs leading-relaxed text-[var(--text-muted)]">
        {{ quizStore.error }}
      </p>
    </div>

    <!-- Generating state -->
    <div v-if="quizStore.isGenerating" class="flex-1 flex flex-col items-center justify-center gap-3 p-4">
      <div class="w-8 h-8 border-2 border-[var(--border-focus)] border-t-transparent rounded-full animate-spin" />
      <p class="text-sm text-[var(--text-muted)]">{{ generatingLabel }}</p>
      <p class="text-xs text-[var(--text-faint)]">
        {{ t('quiz.loaded_count', { count: quizStore.questions.length }) }}
      </p>
    </div>

    <!-- Answering state -->
    <div
      v-else-if="
        quizStore.hasQuestions && !quizStore.showResults && quizStore.quizState === 'answering' && currentQuestion
      "
      class="flex-1 flex flex-col overflow-y-auto p-4 space-y-4"
    >
      <QuestionCard
        :question="currentQuestion"
        :current-index="quizStore.currentIndex"
        :total="quizStore.questions.length"
        :selected-options="selectedOptions"
        :submitted="submitted"
        @select-option="handleSelectOption"
      />

      <!-- Short answer input -->
      <AnswerInput v-if="currentQuestion.question_type === 'short'" v-model="shortAnswer" :disabled="submitted" />

      <!-- Reasoning input (advanced mode) -->
      <ReasoningInput v-if="mode === 'advanced'" v-model="reasoning" :disabled="submitted" />

      <!-- Submit / Next buttons -->
      <div class="pt-2 space-y-2">
        <button
          v-if="!submitted"
          class="w-full py-2.5 rounded-md text-sm font-semibold transition-colors btn-press"
          :class="
            canSubmit
              ? 'bg-[var(--accent-purple)] text-[var(--bg-base)] hover:bg-[var(--accent-lavender)]'
              : 'bg-[var(--bg-active)] text-[var(--text-muted)] cursor-not-allowed'
          "
          :disabled="!canSubmit"
          data-testid="submit-answer"
          @click="handleSubmit"
        >
          {{ mode === 'advanced' ? t('quiz.submit_diagnosis') : t('quiz.submit') }}
        </button>

        <template v-else>
          <!-- Explanation after submit -->
          <div v-if="currentQuestion.explanation" class="bg-[var(--bg-base)] rounded-lg p-3">
            <p class="text-xs text-[var(--text-muted)] mb-1">{{ t('quiz.explanation') }}</p>
            <MarkdownContent
              class="text-sm text-[var(--text-secondary)] leading-relaxed"
              :content="currentQuestion.explanation"
            />
          </div>

          <button
            class="w-full py-2.5 rounded-md text-sm font-semibold bg-[var(--bg-elevated)] text-[var(--text-primary)] hover:bg-[var(--bg-active)] transition-colors"
            data-testid="next-question"
            @click="handleNext"
          >
            {{ quizStore.isLastQuestion ? t('quiz.result') : t('quiz.next') }}
          </button>
        </template>
      </div>
    </div>

    <!-- Diagnosing state (advanced mode) -->
    <div v-else-if="quizStore.quizState === 'diagnosing'" class="flex-1 flex flex-col overflow-y-auto p-4 space-y-4">
      <h3 class="text-xs font-semibold uppercase tracking-wider text-[var(--accent-purple)]">
        {{ t('quiz.diagnosis') }}
      </h3>
      <DiagnosisChat
        :messages="quizStore.diagnosisMessages"
        :active="true"
        :completed="false"
        :submitting="diagnosisSubmitting"
        :phase="quizStore.diagnosisPhase"
        @send-reply="handleDiagnosisReply"
        @end-diagnosis="handleEndDiagnosis"
      />
    </div>

    <!-- Report state (advanced mode) -->
    <div
      v-else-if="quizStore.quizState === 'report' && quizStore.diagnosisReport"
      class="flex-1 flex flex-col overflow-y-auto p-4 space-y-4"
    >
      <DiagnosisReportComponent
        :report="quizStore.diagnosisReport"
        :note-title="quizStore.activeNoteTitle ?? readerStore.currentNote?.title"
        :note-path="quizStore.activeNotePath ?? explorerStore.selectedPath"
      />

      <div class="space-y-2 pt-2">
        <button
          class="w-full py-2.5 rounded-md text-sm font-semibold bg-[var(--accent-purple)] text-[var(--bg-base)] hover:bg-[var(--accent-lavender)] transition-colors disabled:cursor-wait disabled:bg-[var(--bg-active)] disabled:text-[var(--text-muted)]"
          :disabled="
            currentQuestion
              ? mistakeStore.isSaving(currentQuestion.id) || mistakeStore.isSaved(currentQuestion.id)
              : true
          "
          @click="handleSaveMistakeFromDiagnosis"
        >
          {{
            currentQuestion && mistakeStore.isSaved(currentQuestion.id)
              ? t('common.success')
              : currentQuestion && mistakeStore.isSaving(currentQuestion.id)
                ? t('common.loading')
                : t('quiz.save_mistake')
          }}
        </button>
        <p
          v-if="currentQuestion && mistakeStore.errorFor(currentQuestion.id)"
          class="text-xs text-[var(--color-error)]"
        >
          {{ mistakeStore.errorFor(currentQuestion.id) }}
        </p>
        <button
          class="w-full py-2.5 rounded-md text-sm font-medium bg-[var(--bg-elevated)] text-[var(--text-primary)] hover:bg-[var(--bg-active)] transition-colors"
          @click="handleNextAfterReport"
        >
          {{ quizStore.isLastQuestion ? t('quiz.result') : t('quiz.next') }}
        </button>
      </div>
    </div>

    <!-- Result state -->
    <div v-else-if="quizStore.showResults" class="flex-1 overflow-y-auto p-4">
      <QuizResult
        data-testid="quiz-result"
        :mode="mode"
        :reasoning="reasoning"
        :diagnosis-report="quizStore.diagnosisReport"
        @new-quiz="handleNewQuiz"
        @retry-wrong="handleRetryWrong"
      />
    </div>

    <!-- Idle state -->
    <div v-else class="flex-1 flex items-center justify-center p-4">
      <p class="text-sm text-[var(--text-faint)]">{{ t('reader.no_content') }}</p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch } from 'vue';
import { useQuizStore } from '@/stores/quiz';
import { useExplorerStore } from '@/stores/explorer';
import { useReaderStore } from '@/stores/reader';
import { useMistakeStore } from '@/stores/mistakes';
import { useSettingsStore } from '@/stores/settings';
import { useI18n } from '@/composables/useI18n';
import MarkdownContent from '@/components/common/MarkdownContent.vue';
import QuestionCard from './QuestionCard.vue';
import AnswerInput from './AnswerInput.vue';
import ReasoningInput from './ReasoningInput.vue';
import DiagnosisChat from './DiagnosisChat.vue';
import DiagnosisReportComponent from './DiagnosisReport.vue';
import QuizResult from './QuizResult.vue';
import type { QuizMode } from '@/stores/quiz';
import type { MistakeEntry } from '@/types/mistake';
import { canSubmitQuizAnswer } from '@/utils/answer';
import { createLocalId } from '@/utils/id';

const props = defineProps<{
  mode: QuizMode;
}>();

const quizStore = useQuizStore();
const explorerStore = useExplorerStore();
const readerStore = useReaderStore();
const mistakeStore = useMistakeStore();
const settingsStore = useSettingsStore();
const { t } = useI18n();

const selectedOptions = ref<number[]>([]);
const shortAnswer = ref('');
const reasoning = ref('');
const submitted = ref(false);
const diagnosisSubmitting = ref(false);

const currentQuestion = computed(() => quizStore.currentQuestion);

// Mirrors QuizGenerator's label, but QuizSession is what is rendered while the
// quiz is generating (QuizGenerator is unmounted at that point).
const generatingLabel = computed(() => {
  const phase = quizStore.generatingPhase;
  if (phase === 'requesting_model') return t('quiz.phase_requesting');
  if (phase === 'parsing_response') return t('quiz.phase_parsing');
  return t('quiz.generating');
});

// Record activity when quiz completes (for streak tracking)
watch(
  () => quizStore.showResults,
  (showing) => {
    if (showing) settingsStore.recordActivity();
  }
);

const canSubmit = computed(() => {
  return canSubmitQuizAnswer(
    currentQuestion.value,
    selectedOptions.value,
    shortAnswer.value,
    props.mode,
    reasoning.value
  );
});

function handleSelectOption(index: number) {
  if (!submitted.value) {
    if (currentQuestion.value?.question_type === 'multiple') {
      selectedOptions.value = selectedOptions.value.includes(index)
        ? selectedOptions.value.filter((value) => value !== index)
        : [...selectedOptions.value, index];
    } else {
      selectedOptions.value = [index];
    }
  }
}

function handleSubmit() {
  if (!currentQuestion.value || !canSubmit.value) return;

  const answer =
    currentQuestion.value.question_type === 'short'
      ? shortAnswer.value
      : selectedOptions.value
          .slice()
          .sort((a, b) => a - b)
          .map((index) => String.fromCharCode(65 + index))
          .join(',');

  quizStore.submitAnswer(currentQuestion.value.id, answer);
  submitted.value = true;

  if (props.mode === 'advanced') {
    startDiagnosis(answer);
  }
}

async function startDiagnosis(answer: string) {
  if (!currentQuestion.value) return;
  const notePath = quizStore.activeNotePath || explorerStore.selectedPath || '';
  await quizStore.startDiagnosis(
    currentQuestion.value.question,
    currentQuestion.value.answer,
    answer,
    reasoning.value,
    notePath
  );
  if (quizStore.quizState === 'answering' && quizStore.error) {
    submitted.value = false;
  }
}

async function handleDiagnosisReply(text: string) {
  diagnosisSubmitting.value = true;
  try {
    await quizStore.continueDiagnosis(text);
  } finally {
    diagnosisSubmitting.value = false;
  }
}

async function handleEndDiagnosis() {
  await quizStore.finishDiagnosis();
}

function handleNext() {
  submitted.value = false;
  selectedOptions.value = [];
  shortAnswer.value = '';
  reasoning.value = '';

  if (quizStore.isLastQuestion) {
    quizStore.finishQuiz();
  } else {
    quizStore.nextQuestion();
  }
}

function handleNextAfterReport() {
  if (currentQuestion.value && quizStore.diagnosisReport) {
    quizStore.recordAdvancedContext(
      currentQuestion.value.id,
      reasoning.value,
      quizStore.diagnosisMessages,
      quizStore.diagnosisReport
    );
  }

  if (quizStore.isLastQuestion) {
    quizStore.finishQuiz();
  } else {
    submitted.value = false;
    selectedOptions.value = [];
    shortAnswer.value = '';
    reasoning.value = '';
    quizStore.clearDiagnosis();
    quizStore.nextQuestion();
  }
}

async function handleSaveMistakeFromDiagnosis() {
  if (!currentQuestion.value) return;
  const answer = quizStore.userAnswers.get(currentQuestion.value.id);
  const answerStr = answer ? answer : '';
  const notePath = quizStore.activeNotePath || explorerStore.selectedPath || '';
  const noteTitle = quizStore.activeNoteTitle || readerStore.currentNote?.title || '';

  const entry: MistakeEntry = {
    id: createLocalId('mistake'),
    note_path: notePath,
    note_title: noteTitle,
    question: currentQuestion.value.question,
    user_answer: answerStr,
    correct_answer: currentQuestion.value.answer,
    explanation: currentQuestion.value.explanation,
    mode: 'advanced',
    user_reasoning: reasoning.value || undefined,
    diagnosis: quizStore.diagnosisReport
      ? {
          rounds: quizStore.diagnosisMessages.length,
          conversation: quizStore.diagnosisMessages,
          final_report: quizStore.diagnosisReport,
        }
      : undefined,
    created_at: new Date().toISOString(),
    review_count: 0,
    ease_factor: 2.5,
    interval_days: 0,
  };

  await mistakeStore.saveEntry(currentQuestion.value.id, entry);
}

function handleNewQuiz() {
  quizStore.reset();
  submitted.value = false;
  selectedOptions.value = [];
  shortAnswer.value = '';
  reasoning.value = '';
  quizStore.clearDiagnosis();
}

function handleRetryWrong() {
  quizStore.retryWrongAnswers();
  submitted.value = false;
  selectedOptions.value = [];
  shortAnswer.value = '';
  reasoning.value = '';
  quizStore.clearDiagnosis();
}
</script>
