import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import type { QuizQuestion, DiagnosisRound, DiagnosisReport } from '../types';
import { generateDiagnosisReport, generateQuiz, submitAnswerAdvanced, diagnoseFollowUp } from '../services/quiz';
import type { QuizStreamParams } from '../types/quiz';
import type { DiagnosisContext } from '../types/mistake';
import { isQuizAnswerCorrect } from '../utils/answer';
import { useRequestId } from '../composables/useRequestId';
import { translate } from '../utils/i18n';

export type QuizMode = 'basic' | 'advanced';
export type QuizState = 'idle' | 'generating' | 'answering' | 'diagnosing' | 'report' | 'result';

export const useQuizStore = defineStore('quiz', () => {
  const mode = ref<QuizMode>('basic');
  const quizState = ref<QuizState>('idle');
  const questions = ref<QuizQuestion[]>([]);
  const currentIndex = ref(0);
  const answers = ref<Map<string, string>>(new Map());
  const userReasoning = ref('');
  const sessionId = ref<string | null>(null);
  const diagnosisMessages = ref<DiagnosisRound[]>([]);
  const diagnosisReport = ref<DiagnosisReport | null>(null);
  const advancedReasoning = ref<Map<string, string>>(new Map());
  const diagnosisContexts = ref<Map<string, DiagnosisContext>>(new Map());
  // Questions the learner graded as correct themselves, overriding the
  // automatic (exact-match) verdict for free-text answers.
  const overrides = ref<Set<string>>(new Set());
  const error = ref<string | null>(null);
  const generatingPhase = ref<string | null>(null);
  const diagnosisPhase = ref<string | null>(null);
  // True while a diagnosis round (initial or follow-up) is streaming, and while
  // the final report is being generated. The backend allows one turn at a time,
  // so both must block any second request.
  const diagnosisStreaming = ref(false);
  const reporting = ref(false);
  // Frozen at generation time so switching notes cannot re-home a running
  // quiz, its diagnosis, or the mistakes saved from it.
  const activeNotePath = ref<string | null>(null);
  const activeNoteTitle = ref<string | null>(null);

  // Guards every stream callback against stale events and aborts the web
  // transport when a newer flow (or reset) supersedes the running one.
  const streamRequests = useRequestId();
  let activeAbort: AbortController | null = null;

  function beginStream(): { requestId: number; signal: AbortSignal } {
    activeAbort?.abort();
    const controller = new AbortController();
    activeAbort = controller;
    return { requestId: streamRequests.next(), signal: controller.signal };
  }

  const currentQuestion = computed(() => questions.value[currentIndex.value] ?? null);
  const totalQuestions = computed(() => questions.value.length);
  const isGenerating = computed(() => quizState.value === 'generating');
  const hasSession = computed(() => questions.value.length > 0);
  const hasQuestions = computed(() => questions.value.length > 0);
  const showResults = computed(() => quizState.value === 'result');
  const isLastQuestion = computed(() => currentIndex.value >= questions.value.length - 1);
  const userAnswers = computed(() => answers.value);
  const answeredCount = computed(() => questions.value.filter((q) => answers.value.has(q.id)).length);
  const allAnswered = computed(() => questions.value.length > 0 && answeredCount.value === questions.value.length);
  const progress = computed(() =>
    questions.value.length > 0 ? ((currentIndex.value + 1) / questions.value.length) * 100 : 0
  );
  const score = computed(() => {
    if (questions.value.length === 0) return 0;
    let correct = 0;
    for (const q of questions.value) {
      if (isQuestionCorrect(q)) {
        correct++;
      }
    }
    return Math.round((correct / questions.value.length) * 100);
  });

  function isQuestionCorrect(q: QuizQuestion): boolean {
    return overrides.value.has(q.id) || isQuizAnswerCorrect(q, answers.value.get(q.id));
  }

  function setOverride(questionId: string, value: boolean) {
    const next = new Set(overrides.value);
    if (value) {
      next.add(questionId);
    } else {
      next.delete(questionId);
    }
    overrides.value = next;
  }

  function isOverridden(questionId: string): boolean {
    return overrides.value.has(questionId);
  }

  function setMode(newMode: QuizMode) {
    mode.value = newMode;
  }

  function reset() {
    activeAbort?.abort();
    activeAbort = null;
    streamRequests.next();
    quizState.value = 'idle';
    questions.value = [];
    currentIndex.value = 0;
    answers.value = new Map();
    userReasoning.value = '';
    sessionId.value = null;
    diagnosisMessages.value = [];
    diagnosisReport.value = null;
    advancedReasoning.value = new Map();
    diagnosisContexts.value = new Map();
    overrides.value = new Set();
    error.value = null;
    generatingPhase.value = null;
    diagnosisPhase.value = null;
    diagnosisStreaming.value = false;
    reporting.value = false;
    activeNotePath.value = null;
    activeNoteTitle.value = null;
  }

  function retryWrongAnswers() {
    const frozenPath = activeNotePath.value;
    const frozenTitle = activeNoteTitle.value;
    const wrongQuestions = questions.value.filter((q) => !isQuestionCorrect(q));
    if (wrongQuestions.length === 0) return;
    reset();
    activeNotePath.value = frozenPath;
    activeNoteTitle.value = frozenTitle;
    questions.value = wrongQuestions;
    quizState.value = 'answering';
  }

  function addQuestion(q: QuizQuestion) {
    questions.value.push(q);
  }

  function setAnswer(questionId: string, answer: string) {
    answers.value.set(questionId, answer);
  }

  function submitAnswer(questionId: string, answer: string) {
    setAnswer(questionId, answer);
  }

  function nextQuestion() {
    if (currentIndex.value < questions.value.length - 1) {
      currentIndex.value++;
    }
  }

  function goToQuestion(index: number) {
    if (index < 0 || index >= questions.value.length) return;
    currentIndex.value = index;
  }

  /// Persist the learner's explanation per question so revisiting an answered
  /// question can show it again and diagnosis/saving can reuse it.
  function setQuestionReasoning(questionId: string, text: string) {
    const trimmed = text.trim();
    if (trimmed) {
      advancedReasoning.value.set(questionId, trimmed);
    } else {
      advancedReasoning.value.delete(questionId);
    }
  }

  function finishQuiz() {
    quizState.value = 'result';
  }

  function addDiagnosisMessage(round: DiagnosisRound) {
    diagnosisMessages.value.push(round);
  }

  function setDiagnosisReport(report: DiagnosisReport) {
    diagnosisReport.value = report;
    quizState.value = 'report';
  }

  function recordAdvancedContext(
    questionId: string,
    reasoning: string,
    conversation: DiagnosisRound[],
    report: DiagnosisReport
  ) {
    const trimmedReasoning = reasoning.trim();
    if (trimmedReasoning) {
      advancedReasoning.value.set(questionId, trimmedReasoning);
    }
    diagnosisContexts.value.set(questionId, {
      rounds: conversation.length,
      conversation: [...conversation],
      final_report: report,
    });
  }

  function advancedReasoningFor(questionId: string): string | undefined {
    return advancedReasoning.value.get(questionId);
  }

  function diagnosisContextFor(questionId: string): DiagnosisContext | undefined {
    return diagnosisContexts.value.get(questionId);
  }

  function clearDiagnosis() {
    sessionId.value = null;
    diagnosisMessages.value = [];
    diagnosisReport.value = null;
    diagnosisPhase.value = null;
    if (quizState.value === 'diagnosing' || quizState.value === 'report') {
      quizState.value = 'answering';
    }
  }

  function failDiagnosis(message: string) {
    error.value = message;
    sessionId.value = null;
    diagnosisMessages.value = [];
    diagnosisReport.value = null;
    diagnosisPhase.value = null;
    quizState.value = 'answering';
  }

  /// Abandon a running diagnosis and return to the answered question. Aborting
  /// the stream keeps late events from re-opening the diagnosis after the
  /// learner has already left it.
  function cancelDiagnosis() {
    activeAbort?.abort();
    activeAbort = null;
    streamRequests.next();
    error.value = null;
    diagnosisStreaming.value = false;
    reporting.value = false;
    clearDiagnosis();
  }

  async function startQuiz(params: QuizStreamParams, noteTitle?: string | null) {
    reset();
    activeNotePath.value = params.path;
    activeNoteTitle.value = noteTitle ?? null;
    quizState.value = 'generating';
    generatingPhase.value = null;
    const { requestId, signal } = beginStream();
    const failGeneration = (message: string) => {
      if (!streamRequests.isLatest(requestId)) return;
      questions.value = [];
      currentIndex.value = 0;
      answers.value = new Map();
      error.value = message;
      generatingPhase.value = null;
      quizState.value = 'idle';
    };
    try {
      await generateQuiz(
        params,
        (phase) => {
          if (!streamRequests.isLatest(requestId)) return;
          generatingPhase.value = phase;
        },
        (q) => {
          if (!streamRequests.isLatest(requestId)) return;
          addQuestion(q);
        },
        (total) => {
          if (!streamRequests.isLatest(requestId)) return;
          if (total <= 0 || questions.value.length === 0) {
            failGeneration(translate('quiz.no_questions', 'No questions generated'));
            return;
          }
          generatingPhase.value = null;
          quizState.value = 'answering';
        },
        (err) => {
          failGeneration(err);
        },
        { signal }
      );
      // A stream that closes without `done`, `error` or an abort leaves the UI
      // spinning forever. Treat that as a retryable failure.
      if (streamRequests.isLatest(requestId) && quizState.value === 'generating') {
        failGeneration(translate('quiz.generation_ended', 'Generation stream ended unexpectedly'));
      }
    } catch (e) {
      // An aborted stream was superseded on purpose, not a generation failure.
      if (!streamRequests.isLatest(requestId)) return;
      failGeneration(String(e));
    }
  }

  async function startDiagnosis(
    question: string,
    correctAnswer: string,
    userAnswer: string,
    userReasoning: string,
    notePath: string
  ) {
    const { requestId, signal } = beginStream();
    const frozenNotePath = activeNotePath.value ?? notePath;
    diagnosisStreaming.value = true;
    quizState.value = 'diagnosing';
    error.value = null;
    sessionId.value = null;
    diagnosisMessages.value = [];
    diagnosisReport.value = null;
    try {
      const sid = await submitAnswerAdvanced(
        question,
        correctAnswer,
        userAnswer,
        userReasoning,
        frozenNotePath,
        (phase) => {
          if (!streamRequests.isLatest(requestId)) return;
          diagnosisPhase.value = phase;
        },
        (data) => {
          if (!streamRequests.isLatest(requestId)) return;
          addDiagnosisMessage(data);
        },
        (data) => {
          if (!streamRequests.isLatest(requestId)) return;
          addDiagnosisMessage({
            role: 'ai',
            content: data.question,
            blind_spots: data.blind_spots,
            follow_up: data.question,
            ...(data.whiteboard_blocks?.length ? { whiteboard_blocks: data.whiteboard_blocks } : {}),
          });
        },
        (report) => {
          if (!streamRequests.isLatest(requestId)) return;
          setDiagnosisReport(report);
        },
        (err) => {
          if (!streamRequests.isLatest(requestId)) return;
          failDiagnosis(err);
        },
        { signal }
      );
      if (!streamRequests.isLatest(requestId)) return;
      // No initial/error event means the connection closed before the backend
      // produced anything; otherwise the input would be stuck on "diagnosing".
      if (quizState.value === 'diagnosing' && diagnosisMessages.value.length === 0 && !error.value) {
        failDiagnosis(translate('quiz.diagnosis_ended', 'Diagnosis stream ended unexpectedly'));
        return;
      }
      if (!error.value) {
        sessionId.value = sid;
      }
    } catch (e) {
      if (!streamRequests.isLatest(requestId)) return;
      failDiagnosis(String(e));
    } finally {
      if (streamRequests.isLatest(requestId)) diagnosisStreaming.value = false;
    }
  }

  async function continueDiagnosis(userReply: string) {
    if (!sessionId.value || diagnosisStreaming.value || reporting.value) return;
    const { requestId, signal } = beginStream();
    diagnosisStreaming.value = true;
    error.value = null;
    // Show the learner's reply immediately; waiting for the follow-up callback
    // loses it from the transcript/export when the request fails.
    addDiagnosisMessage({ role: 'user', content: userReply, blind_spots: [] });
    try {
      await diagnoseFollowUp(
        sessionId.value,
        userReply,
        (phase) => {
          if (!streamRequests.isLatest(requestId)) return;
          diagnosisPhase.value = phase;
        },
        (data) => {
          if (!streamRequests.isLatest(requestId)) return;
          addDiagnosisMessage({
            role: 'ai',
            content: data.question,
            blind_spots: data.blind_spots,
            follow_up: data.question,
            ...(data.whiteboard_blocks?.length ? { whiteboard_blocks: data.whiteboard_blocks } : {}),
          });
        },
        (report) => {
          if (!streamRequests.isLatest(requestId)) return;
          setDiagnosisReport(report);
        },
        (err) => {
          if (!streamRequests.isLatest(requestId)) return;
          error.value = err;
        },
        { signal }
      );
    } catch (e) {
      if (!streamRequests.isLatest(requestId)) return;
      error.value = String(e);
    } finally {
      if (streamRequests.isLatest(requestId)) diagnosisStreaming.value = false;
    }
  }

  async function finishDiagnosis() {
    if (!sessionId.value || diagnosisStreaming.value || reporting.value) return;
    reporting.value = true;
    error.value = null;
    try {
      const report = await generateDiagnosisReport(sessionId.value);
      setDiagnosisReport(report);
    } catch (e) {
      error.value = String(e);
    } finally {
      reporting.value = false;
    }
  }

  return {
    mode,
    quizState,
    questions,
    currentIndex,
    answers,
    userReasoning,
    sessionId,
    diagnosisMessages,
    diagnosisReport,
    diagnosisPhase,
    advancedReasoning,
    diagnosisContexts,
    overrides,
    error,
    generatingPhase,
    diagnosisStreaming,
    reporting,
    activeNotePath,
    activeNoteTitle,
    currentQuestion,
    totalQuestions,
    isGenerating,
    hasSession,
    hasQuestions,
    showResults,
    isLastQuestion,
    userAnswers,
    answeredCount,
    allAnswered,
    progress,
    score,
    setMode,
    reset,
    retryWrongAnswers,
    addQuestion,
    setAnswer,
    submitAnswer,
    nextQuestion,
    goToQuestion,
    setQuestionReasoning,
    finishQuiz,
    addDiagnosisMessage,
    setDiagnosisReport,
    recordAdvancedContext,
    advancedReasoningFor,
    diagnosisContextFor,
    isQuestionCorrect,
    setOverride,
    isOverridden,
    clearDiagnosis,
    cancelDiagnosis,
    startQuiz,
    startDiagnosis,
    continueDiagnosis,
    finishDiagnosis,
  };
});
