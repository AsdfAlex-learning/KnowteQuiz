import { mount } from '@vue/test-utils';
import { nextTick } from 'vue';
import { createPinia, setActivePinia } from 'pinia';
import { afterEach, describe, expect, it, vi } from 'vitest';
import QuizGenerator from './QuizGenerator.vue';
import { useExplorerStore } from '@/stores/explorer';
import { useReaderStore } from '@/stores/reader';
import { useQuizStore } from '@/stores/quiz';
import { useMistakeStore } from '@/stores/mistakes';
import { makeQuestion } from '@/test/fixtures';
import { useSettingsStore } from '@/stores/settings';
import { extractKnowledgePoints, generateQuiz } from '@/services/quiz';

vi.mock('@/composables/useI18n', () => ({
  useI18n: () => ({
    t: (key: string) => {
      const translations: Record<string, string> = {
        'panel.quiz': 'Quiz',
        'reader.no_file': 'No file open',
        'common.error': 'Error',
        'settings_page.single_choice': 'Single Choice',
        'settings_page.multiple_choice': 'Multiple Choice',
        'settings_page.short_answer': 'Short Answer',
        'settings_page.basic': 'Basic',
        'settings_page.advanced': 'Advanced',
        'settings_page.easy': 'Easy',
        'settings_page.medium': 'Medium',
        'settings_page.hard': 'Hard',
        'settings_page.question_types': 'Question Types',
        'quiz.start': 'Start Quiz',
        'quiz.generating': 'Generating...',
        'quiz.phase_requesting': 'Requesting model...',
        'quiz.phase_parsing': 'Parsing response...',
      };
      return translations[key] || key;
    },
    locale: { value: 'en' },
    availableLocales: [],
    setLocale: () => {},
  }),
}));

vi.mock('@/services/quiz', () => ({
  generateQuiz: vi.fn(),
  extractKnowledgePoints: vi.fn(),
  submitAnswerAdvanced: vi.fn(),
  diagnoseFollowUp: vi.fn(),
  generateDiagnosisReport: vi.fn(),
  cleanupSessions: vi.fn(),
}));

describe('QuizGenerator', () => {
  afterEach(() => {
    vi.clearAllMocks();
  });

  function mockGeneratedQuiz() {
    vi.mocked(generateQuiz).mockImplementation(async (_params, _onPhase, onChunk, onDone) => {
      onChunk(makeQuestion({ question: 'Which claim is true?', answer: 'A', explanation: 'Alpha is true.' }));
      onDone(1);
    });
  }

  /**
   * The start button is gated on having an endpoint configured. Tests exercise
   * the generation flow itself, so give them a configured endpoint.
   */
  function useConfiguredLlm() {
    useSettingsStore().settings.llm.base_url = 'http://localhost:11434/v1';
  }

  it('starts an advanced quiz when advanced mode is selected', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useConfiguredLlm();
    const explorerStore = useExplorerStore();
    explorerStore.selectedPath = '/notes/rust.md';
    mockGeneratedQuiz();

    const wrapper = mount(QuizGenerator, {
      global: {
        plugins: [pinia],
      },
    });
    await nextTick();

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Advanced')
      ?.trigger('click');
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Start Quiz')
      ?.trigger('click');

    expect(useQuizStore().mode).toBe('advanced');
  });

  it('clears stale mistake save state before starting a new quiz', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useConfiguredLlm();
    const explorerStore = useExplorerStore();
    explorerStore.selectedPath = '/notes/rust.md';
    const mistakeStore = useMistakeStore();
    mistakeStore.savedIds.add('q1');
    mistakeStore.errors.set('q1', 'old error');
    mockGeneratedQuiz();

    const wrapper = mount(QuizGenerator, {
      global: {
        plugins: [pinia],
      },
    });
    await nextTick();

    const startButton = wrapper.findAll('button').find((button) => button.text() === 'Start Quiz');
    expect(startButton?.exists()).toBe(true);
    expect(startButton?.attributes('disabled')).toBeUndefined();

    await startButton?.trigger('click');

    expect(mistakeStore.isSaved('q1')).toBe(false);
    expect(mistakeStore.errorFor('q1')).toBeNull();
  });

  it('uses quiz defaults that load after the generator is mounted', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useConfiguredLlm();
    const explorerStore = useExplorerStore();
    explorerStore.selectedPath = '/notes/rust.md';
    const settingsStore = useSettingsStore();
    mockGeneratedQuiz();

    const wrapper = mount(QuizGenerator, {
      global: {
        plugins: [pinia],
      },
    });
    await nextTick();

    settingsStore.settings.quiz = {
      ...settingsStore.settings.quiz,
      default_mode: 'basic',
      default_types: ['multiple'],
      default_count: 7,
      default_language: 'en',
      default_difficulty: 'hard',
    };
    await nextTick();

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Start Quiz')
      ?.trigger('click');

    expect(generateQuiz).toHaveBeenCalledWith(
      expect.objectContaining({
        types: ['multiple'],
        count: 7,
        difficulty: 'hard',
        lang: 'en',
      }),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      { signal: expect.any(AbortSignal) }
    );
  });

  it('falls back to supported quiz defaults when saved defaults are invalid', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useConfiguredLlm();
    const explorerStore = useExplorerStore();
    explorerStore.selectedPath = '/notes/rust.md';
    const settingsStore = useSettingsStore();
    mockGeneratedQuiz();

    const wrapper = mount(QuizGenerator, {
      global: {
        plugins: [pinia],
      },
    });
    await nextTick();

    settingsStore.settings.quiz = {
      ...settingsStore.settings.quiz,
      default_types: [],
      default_language: 'fr',
      default_difficulty: 'wild' as never,
    };
    await nextTick();

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Start Quiz')
      ?.trigger('click');

    expect(generateQuiz).toHaveBeenCalledWith(
      expect.objectContaining({
        types: ['single', 'short'],
        difficulty: 'medium',
        lang: 'zh',
      }),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      { signal: expect.any(AbortSignal) }
    );
  });

  it('falls back to a supported quiz count when the saved default count is out of range', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useConfiguredLlm();
    const explorerStore = useExplorerStore();
    explorerStore.selectedPath = '/notes/rust.md';
    const settingsStore = useSettingsStore();
    mockGeneratedQuiz();

    const wrapper = mount(QuizGenerator, {
      global: {
        plugins: [pinia],
      },
    });
    await nextTick();

    settingsStore.settings.quiz = {
      ...settingsStore.settings.quiz,
      default_count: 0,
    };
    await nextTick();

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Start Quiz')
      ?.trigger('click');

    expect(generateQuiz).toHaveBeenCalledWith(
      expect.objectContaining({
        count: 5,
      }),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      { signal: expect.any(AbortSignal) }
    );
  });

  it('uses the loaded default quiz mode when starting a quiz', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useConfiguredLlm();
    const explorerStore = useExplorerStore();
    explorerStore.selectedPath = '/notes/rust.md';
    const settingsStore = useSettingsStore();
    mockGeneratedQuiz();

    const wrapper = mount(QuizGenerator, {
      global: {
        plugins: [pinia],
      },
    });
    await nextTick();

    settingsStore.settings.quiz = {
      ...settingsStore.settings.quiz,
      default_mode: 'advanced',
    };
    await nextTick();

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Start Quiz')
      ?.trigger('click');

    expect(useQuizStore().mode).toBe('advanced');
  });

  it('does not mutate saved quiz default types when toggling generator types', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useConfiguredLlm();
    const settingsStore = useSettingsStore();
    settingsStore.settings.quiz.default_types = ['single', 'short'];

    const wrapper = mount(QuizGenerator, {
      global: {
        plugins: [pinia],
      },
    });
    await nextTick();

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Multiple Choice')
      ?.trigger('click');

    expect(settingsStore.settings.quiz.default_types).toEqual(['single', 'short']);
  });

  it('lets the learner pick note headings or custom knowledge points as the quiz scope', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useConfiguredLlm();
    const explorerStore = useExplorerStore();
    const readerStore = useReaderStore();
    explorerStore.selectedPath = '/notes/rust.md';
    readerStore.currentNote = {
      path: '/notes/rust.md',
      title: 'Rust',
      content: '# Rust\n\n## Ownership\n\n## Borrowing\n',
      metadata: {},
    };
    mockGeneratedQuiz();

    const wrapper = mount(QuizGenerator, {
      global: {
        plugins: [pinia],
      },
    });
    await nextTick();

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Ownership')
      ?.trigger('click');
    await wrapper.get('[data-testid="custom-topics"]').setValue('CNF, CKY');
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Start Quiz')
      ?.trigger('click');

    expect(generateQuiz).toHaveBeenCalledWith(
      expect.objectContaining({
        topics: ['Ownership', 'CNF', 'CKY'],
      }),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      { signal: expect.any(AbortSignal) }
    );
  });

  it('lets the learner confirm local heading points and fall back to AI extraction with instructions', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useConfiguredLlm();
    const explorerStore = useExplorerStore();
    const readerStore = useReaderStore();
    explorerStore.selectedPath = '/notes/rust.md';
    readerStore.currentNote = {
      path: '/notes/rust.md',
      title: 'Rust',
      content: '# Rust\n\n## 1. Ownership\n\n## Borrowing\n',
      metadata: {},
    };
    vi.mocked(extractKnowledgePoints).mockResolvedValue(['Ownership', 'Move semantics']);
    mockGeneratedQuiz();

    const wrapper = mount(QuizGenerator, {
      global: { plugins: [pinia] },
    });
    await nextTick();

    // Local parsing is shown for confirmation first.
    expect(wrapper.find('[data-testid="topics-status"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="topic-Ownership"]').exists()).toBe(true);

    await wrapper.get('[data-testid="topic-instruction"]').setValue('按考点识别');
    await wrapper.get('[data-testid="ai-extract-topics"]').trigger('click');
    await nextTick();

    expect(extractKnowledgePoints).toHaveBeenCalledWith('/notes/rust.md', '按考点识别');
    expect(wrapper.find('[data-testid="topic-Ownership"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="topic-Move semantics"]').exists()).toBe(true);

    await wrapper.get('[data-testid="topic-Move semantics"]').trigger('click');
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Start Quiz')
      ?.trigger('click');

    expect(generateQuiz).toHaveBeenCalledWith(
      expect.objectContaining({ topics: ['Move semantics'] }),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      expect.any(Function),
      { signal: expect.any(AbortSignal) }
    );
  });

  it('surfaces AI topic extraction errors without losing the manual inputs', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    useConfiguredLlm();
    const explorerStore = useExplorerStore();
    const readerStore = useReaderStore();
    explorerStore.selectedPath = '/notes/empty.md';
    readerStore.currentNote = { path: '/notes/empty.md', title: 'Empty', content: 'no headings here', metadata: {} };
    vi.mocked(extractKnowledgePoints).mockRejectedValue(new Error('No LLM endpoint configured'));

    const wrapper = mount(QuizGenerator, {
      global: { plugins: [pinia] },
    });
    await nextTick();

    expect(wrapper.find('[data-testid="topics-empty"]').exists()).toBe(true);
    await wrapper.get('[data-testid="ai-extract-topics"]').trigger('click');
    await nextTick();

    expect(wrapper.get('[data-testid="topics-status"]').text()).toContain('No LLM endpoint configured');
    expect(wrapper.find('[data-testid="custom-topics"]').exists()).toBe(true);
  });
});
