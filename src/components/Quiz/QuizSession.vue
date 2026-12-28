<template>
  <div class="h-full flex flex-col">
    <div
      v-if="quizStore.hasSession && quizStore.error"
      role="alert"
      class="mx-4 mt-4 rounded-[var(--radius-md)] bg-[var(--tint-error)] p-3"
    >
      <p class="t-caption-1 font-semibold text-[var(--color-error)]">{{ t('common.error') }}</p>
      <p class="mt-1 t-caption-1 leading-relaxed text-[var(--label-2)]">
        {{ quizStore.error }}
      </p>
    </div>

    <!-- Generating state -->
    <div v-if="quizStore.isGenerating" class="flex-1 flex flex-col items-center justify-center gap-3 p-4">
      <div class="w-7 h-7 border-2 border-[var(--accent)] border-t-transparent rounded-full animate-spin" />
      <p class="t-footnote text-[var(--label-2)]">{{ generatingLabel }}</p>
      <p class="t-caption-1 text-[var(--label-3)]">
        {{ t('quiz.loaded_count', { count: quizStore.questions.length }) }}
      </p>
      <button class="btn btn--plain" data-testid="cancel-generate" @click="quizStore.reset()">
        {{ t('common.cancel') }}
      </button>
    </div>

    <!-- Answering state -->
    <div
      v-else-if="
        quizStore.hasQuestions && !quizStore.showResults && quizStore.quizState === 'answering' && currentQuestion
      "
      class="flex-1 flex flex-col overflow-y-auto p-4 space-y-4"
    >
      <!-- Question navigator: revisit answered questions or jump between them -->
      <div
        v-if="quizStore.questions.length > 1"
        class="flex flex-wrap gap-1.5"
        role="navigation"
        :aria-label="t('quiz.question_nav')"
        data-testid="question-nav"
      >
        <button
          v-for="(q, idx) in quizStore.questions"
          :key="q.id"
          class="w-7 h-7 rounded-full t-caption-1 font-medium transition-colors"
          :class="
            idx === quizStore.currentIndex
              ? 'bg-[var(--accent)] text-[var(--accent-on)]'
              : quizStore.answers.has(q.id)
                ? 'bg-[var(--fill-2)] text-[var(--label)]'
                : 'bg-[var(--fill-2)] text-[var(--label-3)]'
          "
          :aria-current="idx === quizStore.currentIndex ? 'step' : undefined"
          :aria-label="`${t('quiz.question_nav')} ${idx + 1}`"
          :data-testid="'question-nav-' + (idx + 1)"
          @click="quizStore.goToQuestion(idx)"
        >
          {{ idx + 1 }}
        </button>
      </div>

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

      <!-- Reasoning input: optional in basic mode (can still request AI diagnosis
           after submitting), required before diagnosis in advanced mode. -->
      <div class="space-y-1">
        <ReasoningInput
          :model-value="reasoning"
          :disabled="submitted && mode === 'advanced'"
          @update:model-value="handleReasoningInput"
        />
        <p v-if="mode === 'basic' && !submitted" class="t-caption-2 text-[var(--label-3)]">
          {{ t('quiz.reasoning_optional_hint') }}
        </p>
      </div>

      <!-- Submit / Next buttons -->
      <div class="pt-2 space-y-2">
        <button
          v-if="!submitted"
          class="btn btn--prominent btn--block"
          :disabled="!canSubmit"
          data-testid="submit-answer"
          @click="handleSubmit"
        >
          {{ mode === 'advanced' ? t('quiz.submit_diagnosis') : t('quiz.submit') }}
        </button>

        <template v-else>
          <!-- Explanation after submit -->
          <div
            v-if="currentQuestion.explanation"
            class="bg-[var(--fill-2)] rounded-[var(--radius-lg)] p-3"
            data-testid="explanation"
          >
            <p class="t-caption-1 text-[var(--label-2)] mb-1">{{ t('quiz.explanation') }}</p>
            <MarkdownContent
              class="t-footnote text-[var(--label)] leading-relaxed"
              :content="currentQuestion.explanation"
            />
          </div>

          <!-- Stored diagnosis report for a previously diagnosed question -->
          <details
            v-if="reviewDiagnosisReport"
            class="bg-[var(--fill-2)] rounded-[var(--radius-lg)] p-3"
            data-testid="review-diagnosis"
          >
            <summary class="t-caption-1 font-semibold text-[var(--label-2)] cursor-pointer">
              {{ t('quiz.view_diagnosis') }}
            </summary>
            <div class="mt-3">
              <DiagnosisReportComponent :report="reviewDiagnosisReport" />
            </div>
          </details>

          <!-- Basic mode can hand the learner's own explanation to the LLM for
               diagnosis after they have written it. -->
          <template v-if="mode === 'basic' && !reviewDiagnosisReport">
            <button
              class="btn btn--secondary btn--block"
              :disabled="!reasoning.trim() || diagnosisBusy"
              data-testid="diagnose-reasoning"
              @click="handleRequestDiagnosis"
            >
              {{ t('quiz.diagnose_my_reasoning') }}
            </button>
            <p v-if="!reasoning.trim()" class="t-caption-2 text-[var(--label-3)] text-center">
              {{ t('quiz.diagnose_reasoning_hint') }}
            </p>
          </template>

          <!-- Any answered question (choice or short, correct or wrong) can be
               added to the mistake book manually. -->
          <button
            class="btn btn--secondary btn--block"
            :disabled="mistakeStore.isSaving(currentQuestion.id) || mistakeStore.isSaved(currentQuestion.id)"
            data-testid="save-mistake-current"
            @click="handleSaveCurrentMistake"
          >
            {{
              mistakeStore.isSaved(currentQuestion.id)
                ? t('quiz.saved') + ' ✓'
                : mistakeStore.isSaving(currentQuestion.id)
                  ? '...'
                  : t('quiz.save_mistake')
            }}
          </button>
          <p
            v-if="mistakeStore.errorFor(currentQuestion.id)"
            role="alert"
            class="t-caption-1 text-[var(--color-error)]"
          >
            {{ mistakeStore.errorFor(currentQuestion.id) }}
          </p>

          <button
            v-if="quizStore.allAnswered && !quizStore.isLastQuestion"
            class="btn btn--tinted btn--block"
            data-testid="view-results"
            @click="quizStore.finishQuiz()"
          >
            {{ t('quiz.result') }}
          </button>
          <button class="btn btn--prominent btn--block" data-testid="next-question" @click="handleNext">
            {{ quizStore.isLastQuestion ? t('quiz.result') : t('quiz.next') }}
          </button>
        </template>
      </div>
    </div>

    <!-- Diagnosing state (advanced mode) -->
    <div v-else-if="quizStore.quizState === 'diagnosing'" class="flex-1 flex flex-col overflow-y-auto p-4 space-y-4">
      <h3 class="t-caption-1 font-semibold text-[var(--label-2)]">
        {{ t('quiz.diagnosis') }}
      </h3>
      <DiagnosisChat
        :messages="quizStore.diagnosisMessages"
        :active="true"
        :completed="false"
        :finishable="!!quizStore.sessionId"
        :submitting="diagnosisBusy"
        :end-disabled="endDiagnosisDisabled"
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
          class="btn btn--tinted btn--block"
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
          role="alert"
          class="t-caption-1 text-[var(--color-error)]"
        >
          {{ mistakeStore.errorFor(currentQuestion.id) }}
        </p>
        <button class="btn btn--prominent btn--block" @click="handleNextAfterReport">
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
      <p class="t-footnote text-[var(--label-3)]">{{ t('reader.no_content') }}</p>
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
import { canSubmitQuizAnswer, choiceLettersFromAnswer } from '@/utils/answer';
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

const currentQuestion = computed(() => quizStore.currentQuestion);
const reviewDiagnosisReport = computed(() => {
  const question = currentQuestion.value;
  if (!question) return null;
  return quizStore.diagnosisContextFor(question.id)?.final_report ?? null;
});

const diagnosisBusy = computed(() => quizStore.diagnosisStreaming || quizStore.reporting);

// Skipping stays open while the first round streams (there is no session to
// summarise yet); ending an established diagnosis has to wait for the turn the
// backend is already running.
const endDiagnosisDisabled = computed(() => !!quizStore.sessionId && diagnosisBusy.value);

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

/** Rebuild local inputs when jumping to another (possibly answered) question. */
function syncQuestionState() {
  const question = currentQuestion.value;
  if (!question || !quizStore.answers.has(question.id)) {
    selectedOptions.value = [];
    shortAnswer.value = '';
    reasoning.value = '';
    submitted.value = false;
    return;
  }
  const answer = quizStore.answers.get(question.id) ?? '';
  if (question.question_type === 'short') {
    shortAnswer.value = answer;
    selectedOptions.value = [];
  } else {
    shortAnswer.value = '';
    selectedOptions.value = choiceLettersFromAnswer(answer)
      .map((letter) => letter.charCodeAt(0) - 65)
      .filter((index) => index >= 0 && index < question.options.length);
  }
  reasoning.value = quizStore.advancedReasoningFor(question.id) ?? '';
  submitted.value = true;
}

watch(
  () => [quizStore.currentIndex, currentQuestion.value?.id] as const,
  () => syncQuestionState(),
  { immediate: true }
);

// Keep the stored explanation in sync while the learner edits it in basic mode.
function handleReasoningInput(value: string) {
  reasoning.value = value;
  const question = currentQuestion.value;
  if (question && submitted.value) {
    quizStore.setQuestionReasoning(question.id, value);
  }
}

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
  quizStore.setQuestionReasoning(currentQuestion.value.id, reasoning.value);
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
  // Only the advanced pre-submit flow resets the inputs for a retry; in basic
  // mode the answer is already graded and stays visible with the error banner.
  if (props.mode === 'advanced' && quizStore.quizState === 'answering' && quizStore.error) {
    submitted.value = false;
  }
}

async function handleRequestDiagnosis() {
  if (!currentQuestion.value || !reasoning.value.trim()) return;
  const answer = quizStore.userAnswers.get(currentQuestion.value.id) ?? '';
  quizStore.setQuestionReasoning(currentQuestion.value.id, reasoning.value);
  await startDiagnosis(answer);
}

async function handleDiagnosisReply(text: string) {
  await quizStore.continueDiagnosis(text);
}

async function handleEndDiagnosis() {
  // Without a session there is nothing to summarise, so ending can only skip.
  if (!quizStore.sessionId) {
    quizStore.cancelDiagnosis();
    return;
  }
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

function buildMistakeEntry(question: NonNullable<typeof currentQuestion.value>, diagnosis?: MistakeEntry['diagnosis']) {
  const answer = quizStore.userAnswers.get(question.id) ?? '';
  const notePath = quizStore.activeNotePath || explorerStore.selectedPath || '';
  const noteTitle = quizStore.activeNoteTitle || readerStore.currentNote?.title || '';
  const questionReasoning = quizStore.advancedReasoningFor(question.id) ?? reasoning.value;
  return {
    id: createLocalId('mistake'),
    note_path: notePath,
    note_title: noteTitle,
    question: question.question,
    user_answer: answer,
    correct_answer: question.answer,
    explanation: question.explanation,
    mode: props.mode,
    user_reasoning: questionReasoning || undefined,
    diagnosis,
    created_at: new Date().toISOString(),
    review_count: 0,
    ease_factor: 2.5,
    interval_days: 0,
  } satisfies MistakeEntry;
}

async function handleSaveCurrentMistake() {
  if (!currentQuestion.value) return;
  const entry = buildMistakeEntry(currentQuestion.value, quizStore.diagnosisContextFor(currentQuestion.value.id));
  await mistakeStore.saveEntry(currentQuestion.value.id, entry);
}

async function handleSaveMistakeFromDiagnosis() {
  if (!currentQuestion.value) return;
  const diagnosis = quizStore.diagnosisReport
    ? {
        rounds: quizStore.diagnosisMessages.length,
        conversation: quizStore.diagnosisMessages,
        final_report: quizStore.diagnosisReport,
      }
    : quizStore.diagnosisContextFor(currentQuestion.value.id);
  const entry = buildMistakeEntry(currentQuestion.value, diagnosis);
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
