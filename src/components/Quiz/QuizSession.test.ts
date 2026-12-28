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

  it('lets a basic-mode learner write reasoning after answering and request AI diagnosis', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    quizStore.questions = [
      makeQuestion({ question: 'Which claim is true?', answer: 'B', explanation: 'Beta is true.' }),
    ];
    quizStore.quizState = 'answering';
    quizStore.startDiagnosis = vi.fn(async () => {});

    const wrapper = mount(QuizSession, {
      props: { mode: 'basic' },
      global: { plugins: [pinia] },
    });

    await wrapper
      .findAll('button')
      .find((button) => button.text().includes('Beta'))!
      .trigger('click');
    await wrapper.get('[data-testid="submit-answer"]').trigger('click');

    // The reasoning field stays available after grading in basic mode.
    const textareas = wrapper.findAll('textarea');
    const reasoningInput = textareas[textareas.length - 1]!;
    expect(reasoningInput.attributes('disabled')).toBeUndefined();
    expect(wrapper.get('[data-testid="diagnose-reasoning"]').attributes('disabled')).toBeDefined();

    await reasoningInput.setValue('I chose Beta because it describes moves.');
    await wrapper.get('[data-testid="diagnose-reasoning"]').trigger('click');

    expect(quizStore.startDiagnosis).toHaveBeenCalledWith(
      'Which claim is true?',
      'B',
      'B',
      'I chose Beta because it describes moves.',
      ''
    );
  });

  it('lets the learner add an answered question to the mistake book from the quiz session', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    const mistakeStore = useMistakeStore();
    mistakeStore.saveEntry = vi.fn().mockResolvedValue(true);
    vi.stubGlobal('crypto', undefined);
    quizStore.questions = [
      makeQuestion({ question: 'Which claim is true?', answer: 'B', explanation: 'Beta is true.' }),
    ];
    quizStore.quizState = 'answering';

    const wrapper = mount(QuizSession, {
      props: { mode: 'basic' },
      global: { plugins: [pinia] },
    });

    await wrapper
      .findAll('button')
      .find((button) => button.text().includes('Beta'))!
      .trigger('click');
    await wrapper.get('[data-testid="submit-answer"]').trigger('click');

    await wrapper.get('[data-testid="save-mistake-current"]').trigger('click');

    expect(mistakeStore.saveEntry).toHaveBeenCalledWith(
      'q1',
      expect.objectContaining({
        user_answer: 'B',
        correct_answer: 'B',
        mode: 'basic',
      })
    );
  });

  it('lets the learner revisit previously answered questions', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quizStore = useQuizStore();
    quizStore.questions = [
      makeQuestion({
        id: 'q1',
        question: 'First question?',
        options: ['A. Alpha', 'B. Beta'],
        answer: 'A',
        explanation: 'First explanation.',
      }),
      makeQuestion({
        id: 'q2',
        question: 'Second question?',
        options: ['A. Gamma', 'B. Delta'],
        answer: 'B',
        explanation: 'Second explanation.',
      }),
    ];
    quizStore.quizState = 'answering';

    const wrapper = mount(QuizSession, {
      props: { mode: 'basic' },
      global: { plugins: [pinia] },
    });

    await wrapper
      .findAll('button')
      .find((button) => button.text().includes('Beta'))!
      .trigger('click');
    await wrapper.get('[data-testid="submit-answer"]').trigger('click');
    await wrapper.get('[data-testid="next-question"]').trigger('click');
    await wrapper
      .findAll('button')
      .find((button) => button.text().includes('Delta'))!
      .trigger('click');
    await wrapper.get('[data-testid="submit-answer"]').trigger('click');

    await wrapper.get('[data-testid="question-nav-1"]').trigger('click');
    await nextTick();

    expect(wrapper.get('[data-testid="question-text"]').text()).toContain('First question?');
    expect(wrapper.text()).toContain('First explanation.');
    expect(wrapper.find('[data-testid="submit-answer"]').exists()).toBe(false);
    expect(wrapper.find('[data-testid="save-mistake-current"]').exists()).toBe(true);
  });
});
