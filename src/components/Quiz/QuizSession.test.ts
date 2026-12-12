import { mount } from '@vue/test-utils';
import { nextTick } from 'vue';
import { createPinia, setActivePinia } from 'pinia';
import { afterEach, describe, expect, it, vi } from 'vitest';
import QuizSession from './QuizSession.vue';
import { useQuizStore } from '@/stores/quiz';
import { useMistakeStore } from '@/stores/mistakes';
import type { DiagnosisReport } from '@/types/diagnosis';
import { makeQuestion } from '@/test/fixtures';

vi.mock('@/composables/useI18n', () => ({
  useI18n: () => ({
    t: (key: string) => {
      const translations: Record<string, string> = {
        'common.error': 'Error',
        'quiz.submit_diagnosis': 'Submit & Diagnose',
        'quiz.submit': 'Submit',
        'quiz.result': 'View Results',
        'quiz.next': 'Next Question',
        'quiz.save_mistake': 'Save to Mistake Book',
        'reader.no_content': 'Configure and start a quiz above',
        'quiz.score': 'Score',
        'quiz.wrong': 'Yours',
        'quiz.correct': 'Correct',
        'quiz.retry': 'Start New Quiz',
        'quiz.explanation': 'Explanation',
      };
      return translations[key] || key;
    },
    locale: { value: 'en' },
    availableLocales: [],
    setLocale: () => {},
  }),
}));

const report: DiagnosisReport = {
  summary: 'You confused the ownership transfer rule.',
  blind_spots: [],
  overall_level: 'Needs targeted review',
  next_steps: ['Re-read the move semantics section'],
};

describe('QuizSession', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('shows diagnosis errors inside an active quiz session', () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    quizStore.questions = [
      makeQuestion({
        question: 'Which claim is true?',
        answer: 'A',
        explanation: 'Alpha is true.',
      }),
    ];
    quizStore.quizState = 'diagnosing';
    quizStore.error = 'Session session-1 not found';

    const wrapper = mount(QuizSession, {
      props: { mode: 'advanced' },
      global: {
        plugins: [pinia],
      },
    });

    expect(wrapper.text()).toContain('Session session-1 not found');
  });

  it('keeps the final diagnosis report when moving from the last report to results', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    quizStore.questions = [
      makeQuestion({
        question: 'Which ownership claim is true?',
        options: ['A. Values always copy', 'B. Moves transfer ownership'],
        answer: 'B',
        explanation: 'Ownership moves by default for non-Copy values.',
      }),
    ];
    quizStore.answers = new Map([['q1', 'A']]);
    quizStore.quizState = 'report';
    quizStore.diagnosisReport = report;

    const wrapper = mount(QuizSession, {
      props: { mode: 'advanced' },
      global: {
        plugins: [pinia],
      },
    });

    await wrapper.get('button:last-of-type').trigger('click');

    expect(quizStore.showResults).toBe(true);
    expect(quizStore.diagnosisReport).toEqual(report);
  });

  it('lets the user retry after advanced diagnosis fails', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    quizStore.questions = [
      makeQuestion({
        question: 'Which claim is true?',
        answer: 'B',
        explanation: 'Beta is true.',
      }),
    ];
    quizStore.quizState = 'answering';
    quizStore.startDiagnosis = vi.fn(async () => {
      quizStore.quizState = 'answering';
      quizStore.error = 'Diagnosis failed';
    });

    const wrapper = mount(QuizSession, {
      props: { mode: 'advanced' },
      global: {
        plugins: [pinia],
      },
    });

    const alphaOption = wrapper.findAll('button').find((button) => button.text().includes('Alpha'));
    expect(alphaOption).toBeDefined();
    await alphaOption!.trigger('click');
    await wrapper.get('textarea').setValue('I think Alpha is right.');
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Submit & Diagnose')!
      .trigger('click');
    await Promise.resolve();
    await nextTick();

    expect(wrapper.text()).toContain('Diagnosis failed');
    expect(wrapper.text()).toContain('Submit & Diagnose');
    expect(wrapper.get('textarea').attributes('disabled')).toBeUndefined();
  });

  it('falls back to a local mistake id when saving a diagnosis report without crypto', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    const mistakeStore = useMistakeStore();
    mistakeStore.saveEntry = vi.fn().mockResolvedValue(true);
    vi.stubGlobal('crypto', undefined);

    quizStore.questions = [
      makeQuestion({
        question: 'Which claim is true?',
        answer: 'B',
        explanation: 'Beta is true.',
      }),
    ];
    quizStore.answers = new Map([['q1', 'A']]);
    quizStore.quizState = 'report';
    quizStore.diagnosisReport = report;

    const wrapper = mount(QuizSession, {
      props: { mode: 'advanced' },
      global: {
        plugins: [pinia],
      },
    });

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Save to Mistake Book')!
      .trigger('click');

    expect(mistakeStore.saveEntry).toHaveBeenCalledWith(
      'q1',
      expect.objectContaining({
        id: expect.stringMatching(/^mistake-\d+-[a-z0-9]+$/),
      })
    );
  });

  it('cancels an in-flight generation from the generating state', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    quizStore.quizState = 'generating';
    quizStore.generatingPhase = 'requesting_model';

    const wrapper = mount(QuizSession, {
      props: { mode: 'basic' },
      global: { plugins: [pinia] },
    });

    await wrapper.get('[data-testid="cancel-generate"]').trigger('click');

    expect(quizStore.quizState).toBe('idle');
    expect(quizStore.generatingPhase).toBeNull();
  });

  it('skips a diagnosis that has no session yet', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    quizStore.questions = [makeQuestion({ question: 'Which claim is true?', answer: 'B' })];
    quizStore.quizState = 'diagnosing';
    quizStore.sessionId = null;
    quizStore.diagnosisMessages = [];
    quizStore.finishDiagnosis = vi.fn();

    const wrapper = mount(QuizSession, {
      props: { mode: 'advanced' },
      global: { plugins: [pinia] },
    });

    expect(wrapper.text()).toContain('quiz.skip_diagnosis');
    await wrapper.get('[data-testid="end-diagnosis"]').trigger('click');

    expect(quizStore.finishDiagnosis).not.toHaveBeenCalled();
    expect(quizStore.quizState).toBe('answering');
    expect(quizStore.error).toBeNull();
  });

  it('requests a report when ending a diagnosis that has a session', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    quizStore.questions = [makeQuestion({ question: 'Which claim is true?', answer: 'B' })];
    quizStore.quizState = 'diagnosing';
    quizStore.sessionId = 'session-1';
    quizStore.diagnosisMessages = [{ role: 'ai', content: 'Which definition applies?', blind_spots: [] }];
    quizStore.finishDiagnosis = vi.fn();

    const wrapper = mount(QuizSession, {
      props: { mode: 'advanced' },
      global: { plugins: [pinia] },
    });

    expect(wrapper.text()).toContain('quiz.end_diagnosis_and_view_report');
    await wrapper.get('[data-testid="end-diagnosis"]').trigger('click');

    expect(quizStore.finishDiagnosis).toHaveBeenCalled();
  });

  it('disables ending the diagnosis while a backend turn is running', () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    quizStore.questions = [makeQuestion({ question: 'Which claim is true?', answer: 'B' })];
    quizStore.quizState = 'diagnosing';
    quizStore.sessionId = 'session-1';
    quizStore.diagnosisMessages = [{ role: 'ai', content: 'Which definition applies?', blind_spots: [] }];
    quizStore.diagnosisStreaming = true;

    const wrapper = mount(QuizSession, {
      props: { mode: 'advanced' },
      global: { plugins: [pinia] },
    });

    expect(wrapper.get('[data-testid="end-diagnosis"]').attributes('disabled')).toBeDefined();
  });
});
