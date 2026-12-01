import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useQuizStore } from './quiz';
import { diagnoseFollowUp, generateDiagnosisReport, generateQuiz, submitAnswerAdvanced } from '../services/quiz';
import type { DiagnosisReport } from '../types/diagnosis';
import type { QuizQuestion } from '../types/quiz';

vi.mock('../services/quiz', () => ({
  generateQuiz: vi.fn(),
  submitAnswerAdvanced: vi.fn(),
  diagnoseFollowUp: vi.fn(),
  generateDiagnosisReport: vi.fn(),
}));

const report: DiagnosisReport = {
  summary: 'Review concept boundaries.',
  blind_spots: [],
  overall_level: 'Needs review',
  next_steps: ['Re-read the note'],
};

describe('quiz store answer evaluation', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('scores a choice answer as correct when the model answer includes option text', () => {
    const store = useQuizStore();
    store.addQuestion({
      id: 'q1',
      question_type: 'single',
      question: 'Which letter is first?',
      options: ['A. Alpha', 'B. Beta'],
      answer: 'A. Alpha',
      explanation: 'A is the first letter.',
    });

    store.submitAnswer('q1', 'A');

    expect(store.score).toBe(100);
  });

  it('scores a choice answer as correct when the model answer is only option text', () => {
    const store = useQuizStore();
    store.addQuestion({
      id: 'q1',
      question_type: 'single',
      question: 'Which letter is first?',
      options: ['A. Alpha', 'B. Beta'],
      answer: 'Alpha',
      explanation: 'A is the first letter.',
    });

    store.submitAnswer('q1', 'A');

    expect(store.score).toBe(100);
  });

  it('moves from generation to answering when quiz streaming completes', async () => {
    vi.mocked(generateQuiz).mockImplementation(async (_params, _onPhase, onChunk, onDone) => {
      onChunk({
        id: 'q1',
        question_type: 'single',
        question: 'Which letter is first?',
        options: ['A. Alpha', 'B. Beta'],
        answer: 'A',
        explanation: 'A is first.',
      });
      onDone(1);
    });
    const store = useQuizStore();

    await store.startQuiz({
      path: '/notes/alphabet.md',
      types: ['single'],
      count: 1,
      difficulty: 'easy',
      lang: 'en',
    });

    expect(store.quizState).toBe('answering');
    expect(store.questions).toHaveLength(1);
    expect(store.error).toBeNull();
  });

  it('returns to a retryable state and clears partial questions when generation reports an error', async () => {
    vi.mocked(generateQuiz).mockImplementation(async (_params, _onPhase, onChunk, _onDone, onError) => {
      onChunk({
        id: 'q1',
        question_type: 'single',
        question: 'Partial question',
        options: ['A. Alpha'],
        answer: 'A',
        explanation: 'Partial.',
      });
      onError('Failed to parse quiz response: answer outside options');
    });
    const store = useQuizStore();

    await store.startQuiz({
      path: '/notes/alphabet.md',
      types: ['single'],
      count: 1,
      difficulty: 'easy',
      lang: 'en',
    });

    expect(store.quizState).toBe('idle');
    expect(store.hasQuestions).toBe(false);
    expect(store.error).toContain('answer outside options');
  });

  it('returns to a retryable state when generation completes without questions', async () => {
    vi.mocked(generateQuiz).mockImplementation(async (_params, _onPhase, _onChunk, onDone) => {
      onDone(0);
    });
    const store = useQuizStore();

    await store.startQuiz({
      path: '/notes/alphabet.md',
      types: ['single'],
      count: 1,
      difficulty: 'easy',
      lang: 'en',
    });

    expect(store.quizState).toBe('idle');
    expect(store.hasQuestions).toBe(false);
    expect(store.error).toContain('No questions generated');
  });

  it('returns to a retryable state when generation stream closes without a terminal event', async () => {
    vi.mocked(generateQuiz).mockImplementation(async () => {});
    const store = useQuizStore();

    await store.startQuiz({
      path: '/notes/alphabet.md',
      types: ['single'],
      count: 1,
      difficulty: 'easy',
      lang: 'en',
    });

    expect(store.quizState).toBe('idle');
    expect(store.error).toContain('Generation stream ended unexpectedly');
  });

  it('ignores stale stream events after reset', async () => {
    let captured: { onChunk: (q: QuizQuestion) => void; onDone: (total: number) => void } | null = null;
    vi.mocked(generateQuiz).mockImplementation(async (_params, _onPhase, onChunk, onDone) => {
      captured = { onChunk, onDone };
      // Stream stays in flight; the store considers it superseded below.
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    const store = useQuizStore();

    await store.startQuiz({
      path: '/notes/alphabet.md',
      types: ['single'],
      count: 1,
      difficulty: 'easy',
      lang: 'en',
    });
    store.reset();

    const stale = captured as {
      onChunk: (q: QuizQuestion) => void;
      onDone: (total: number) => void;
    } | null;
    stale?.onChunk({
      id: 'q1',
      question_type: 'single',
      question: 'Stale question',
      options: ['A. Alpha'],
      answer: 'A',
      explanation: 'Stale.',
    });
    stale?.onDone(1);

    expect(store.quizState).toBe('idle');
    expect(store.questions).toHaveLength(0);
    expect(store.error).toBeNull();
  });

  it('freezes the note path at generation for later diagnosis', async () => {
    vi.mocked(generateQuiz).mockImplementation(async (_params, _onPhase, onChunk, onDone) => {
      onChunk({
        id: 'q1',
        question_type: 'single',
        question: 'Which letter is first?',
        options: ['A. Alpha', 'B. Beta'],
        answer: 'A',
        explanation: 'A is first.',
      });
      onDone(1);
    });
    vi.mocked(submitAnswerAdvanced).mockImplementation(
      async (_question, _correctAnswer, _answer, _reasoning, _notePath, _onPhase, onInitial) => {
        onInitial({ role: 'ai', content: 'Diagnosis.', blind_spots: [], follow_up: 'Next?' });
        return 'session-frozen';
      }
    );
    const store = useQuizStore();

    await store.startQuiz(
      { path: '/notes/frozen.md', types: ['single'], count: 1, difficulty: 'easy', lang: 'en' },
      'Frozen note'
    );
    expect(store.activeNotePath).toBe('/notes/frozen.md');
    expect(store.activeNoteTitle).toBe('Frozen note');

    await store.startDiagnosis('Question?', 'B', 'A', 'Because A', '/notes/later.md');

    expect(vi.mocked(submitAnswerAdvanced).mock.calls[0][4]).toBe('/notes/frozen.md');
  });

  it('stores advanced diagnosis messages, session id, and generated report', async () => {
    vi.mocked(submitAnswerAdvanced).mockImplementation(
      async (_question, _correctAnswer, _answer, _reasoning, _notePath, _onPhase, onInitial, _onFollowUp, onReport) => {
        onInitial({
          role: 'ai',
          content: 'Your reasoning skipped the definition.',
          blind_spots: [],
          follow_up: 'Which definition applies here?',
        });
        onReport(report);
        return 'session-1';
      }
    );
    const store = useQuizStore();

    await store.startDiagnosis('Question?', 'B', 'A', 'Because A', '/notes/rust.md');

    expect(store.sessionId).toBe('session-1');
    expect(store.diagnosisMessages).toEqual([
      {
        role: 'ai',
        content: 'Your reasoning skipped the definition.',
        blind_spots: [],
        follow_up: 'Which definition applies here?',
      },
    ]);
    expect(store.diagnosisReport).toEqual(report);
    expect(store.quizState).toBe('report');
  });

  it('clears stale diagnosis errors before starting a new diagnosis', async () => {
    vi.mocked(submitAnswerAdvanced).mockImplementation(
      async (_question, _correctAnswer, _answer, _reasoning, _notePath, _onPhase, onInitial) => {
        onInitial({
          role: 'ai',
          content: 'A valid first round.',
          blind_spots: [],
          follow_up: 'Next?',
        });
        return 'session-2';
      }
    );
    const store = useQuizStore();
    store.error = 'Previous diagnosis failed';

    await store.startDiagnosis('Next question?', 'C', 'B', 'Because B', '/notes/rust.md');

    expect(store.error).toBeNull();
    expect(store.sessionId).toBe('session-2');
  });

  it('returns to answering when initial diagnosis streaming reports an error', async () => {
    vi.mocked(submitAnswerAdvanced).mockImplementation(
      async (
        _question,
        _correctAnswer,
        _answer,
        _reasoning,
        _notePath,
        _onPhase,
        _onInitial,
        _onFollowUp,
        _onReport,
        onError
      ) => {
        onError('Failed to parse diagnosis: missing answer_analysis');
        return 'session-1';
      }
    );
    const store = useQuizStore();

    await store.startDiagnosis('Question?', 'B', 'A', 'Because A', '/notes/rust.md');

    expect(store.quizState).toBe('answering');
    expect(store.sessionId).toBeNull();
    expect(store.error).toContain('missing answer_analysis');
  });

  it('returns to answering when diagnosis stream closes without a terminal event', async () => {
    vi.mocked(submitAnswerAdvanced).mockImplementation(async () => 'session-1');
    const store = useQuizStore();

    await store.startDiagnosis('Question?', 'B', 'A', 'Because A', '/notes/rust.md');

    expect(store.quizState).toBe('answering');
    expect(store.sessionId).toBeNull();
    expect(store.error).toContain('Diagnosis stream ended unexpectedly');
  });

  it('generates a diagnosis report from the current session', async () => {
    vi.mocked(generateDiagnosisReport).mockResolvedValue(report);
    const store = useQuizStore();
    store.sessionId = 'session-1';
    store.quizState = 'diagnosing';

    await store.finishDiagnosis();

    expect(generateDiagnosisReport).toHaveBeenCalledWith('session-1');
    expect(store.diagnosisReport).toEqual(report);
    expect(store.quizState).toBe('report');
  });

  it('clears stale diagnosis errors when generating a report succeeds', async () => {
    vi.mocked(generateDiagnosisReport).mockResolvedValue(report);
    const store = useQuizStore();
    store.sessionId = 'session-1';
    store.quizState = 'diagnosing';
    store.error = 'Previous follow-up failed';

    await store.finishDiagnosis();

    expect(store.error).toBeNull();
    expect(store.diagnosisReport).toEqual(report);
  });

  it('stores user replies and follow-up questions during diagnosis', async () => {
    vi.mocked(diagnoseFollowUp).mockImplementation(async (_sessionId, userReply, _onPhase, onFollowUp) => {
      onFollowUp({
        question: 'How does the definition change your answer?',
        blind_spots: [],
      });
    });
    const store = useQuizStore();
    store.sessionId = 'session-1';
    store.quizState = 'diagnosing';

    await store.continueDiagnosis('I confused two definitions.');

    expect(diagnoseFollowUp).toHaveBeenCalledWith(
      'session-1',
      'I confused two definitions.',
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      { signal: expect.any(AbortSignal) }
    );
    expect(store.diagnosisMessages).toEqual([
      { role: 'user', content: 'I confused two definitions.', blind_spots: [] },
      {
        role: 'ai',
        content: 'How does the definition change your answer?',
        blind_spots: [],
        follow_up: 'How does the definition change your answer?',
      },
    ]);
  });

  it('clears stale diagnosis errors when a follow-up succeeds', async () => {
    vi.mocked(diagnoseFollowUp).mockImplementation(async (_sessionId, userReply, _onPhase, onFollowUp) => {
      onFollowUp({
        question: 'What changes now?',
        blind_spots: [],
      });
    });
    const store = useQuizStore();
    store.sessionId = 'session-1';
    store.quizState = 'diagnosing';
    store.error = 'Previous follow-up failed';

    await store.continueDiagnosis('I found the definition.');

    expect(store.error).toBeNull();
    expect(store.diagnosisMessages).toContainEqual({
      role: 'ai',
      content: 'What changes now?',
      blind_spots: [],
      follow_up: 'What changes now?',
    });
  });

  it('records follow-up errors while keeping the learner reply visible', async () => {
    vi.mocked(diagnoseFollowUp).mockImplementation(
      async (_sessionId, _userReply, _onPhase, _onFollowUp, _onReport, onError) => {
        onError('Session session-1 not found');
      }
    );
    const store = useQuizStore();
    store.sessionId = 'session-1';
    store.quizState = 'diagnosing';
    store.diagnosisMessages = [
      { role: 'ai', content: 'Which definition applies?', blind_spots: [], follow_up: 'Which definition applies?' },
    ];

    await store.continueDiagnosis('My reply');

    expect(store.quizState).toBe('diagnosing');
    expect(store.error).toContain('Session session-1 not found');
    expect(store.diagnosisMessages).toEqual([
      { role: 'ai', content: 'Which definition applies?', blind_spots: [], follow_up: 'Which definition applies?' },
      { role: 'user', content: 'My reply', blind_spots: [] },
    ]);
  });

  it('clears diagnosis state before moving to another question', () => {
    const store = useQuizStore();
    store.sessionId = 'session-1';
    store.diagnosisMessages = [{ role: 'ai', content: 'Old diagnosis', blind_spots: [] }];
    store.diagnosisReport = report;
    store.quizState = 'report';

    store.clearDiagnosis();

    expect(store.sessionId).toBeNull();
    expect(store.diagnosisMessages).toEqual([]);
    expect(store.diagnosisReport).toBeNull();
    expect(store.quizState).toBe('answering');
  });

  it('clears stale generation phase when resetting a quiz session', () => {
    const store = useQuizStore();
    store.quizState = 'generating';
    store.generatingPhase = 'requesting_model';

    store.reset();

    expect(store.generatingPhase).toBeNull();
  });

  it('stores advanced diagnosis context per question and clears it on reset', () => {
    const store = useQuizStore();
    const conversation = [
      { role: 'ai' as const, content: 'Review the definition.', blind_spots: [] },
      { role: 'user' as const, content: 'I mixed up two terms.', blind_spots: [] },
    ];

    store.recordAdvancedContext('q1', 'I chose A because...', conversation, report);

    expect(store.advancedReasoningFor('q1')).toBe('I chose A because...');
    expect(store.diagnosisContextFor('q1')).toEqual({
      rounds: 2,
      conversation,
      final_report: report,
    });

    store.reset();

    expect(store.advancedReasoningFor('q1')).toBeUndefined();
    expect(store.diagnosisContextFor('q1')).toBeUndefined();
  });
});

describe('quiz store generation phase', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('tracks phase changes as the backend emits progress events', async () => {
    vi.mocked(generateQuiz).mockImplementation(async (_params, onPhase, onChunk, onDone) => {
      onPhase('requesting_model');
      onChunk({
        id: 'q1',
        question_type: 'single',
        question: 'Q?',
        options: ['A'],
        answer: 'A',
        explanation: '',
      });
      onPhase('parsing_response');
      onDone(1);
    });
    const store = useQuizStore();

    await store.startQuiz({
      path: '/notes/rust.md',
      types: ['single'],
      count: 1,
      difficulty: 'easy',
      lang: 'en',
    });

    expect(store.isGenerating).toBe(false);
    expect(store.generatingPhase).toBeNull();
    expect(store.quizState).toBe('answering');
  });

  it('clears generating phase on generation errors', async () => {
    vi.mocked(generateQuiz).mockImplementation(async (_params, onPhase, _onChunk, _onDone, onError) => {
      onPhase('requesting_model');
      onError('LLM API error');
    });
    const store = useQuizStore();

    await store.startQuiz({
      path: '/notes/rust.md',
      types: ['single'],
      count: 1,
      difficulty: 'easy',
      lang: 'en',
    });

    expect(store.generatingPhase).toBeNull();
    expect(store.quizState).toBe('idle');
    expect(store.error).toContain('LLM API error');
  });
});
