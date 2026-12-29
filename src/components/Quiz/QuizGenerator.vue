<template>
  <div class="p-4 space-y-5">
    <div class="flex items-center justify-between">
      <h2 class="t-subhead font-semibold text-[var(--label)]">{{ t('panel.quiz') }}</h2>
      <ModeToggle v-model="mode" />
    </div>

    <!-- Question types -->
    <div>
      <span class="t-caption-1 text-[var(--label-2)] mb-1.5 block">{{ t('settings_page.question_types') }}</span>
      <div class="flex flex-wrap gap-1.5">
        <button
          v-for="qt in questionTypes"
          :key="qt.value"
          class="chip"
          :aria-pressed="selectedTypes.includes(qt.value)"
          @click="toggleType(qt.value)"
        >
          {{ qt.label }}
        </button>
      </div>
    </div>

    <!-- Count slider -->
    <label class="block">
      <span class="t-caption-1 text-[var(--label-2)] mb-1.5 flex justify-between">
        {{ t('settings_page.question_count') }}
        <span class="text-[var(--label)] tabular-nums">{{ count }}</span>
      </span>
      <input v-model.number="count" type="range" min="1" max="20" step="1" class="w-full" />
    </label>

    <!-- Difficulty -->
    <label class="block">
      <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('settings_page.difficulty') }}</span>
      <select v-model="difficulty" class="field">
        <option value="easy">{{ t('settings_page.easy') }}</option>
        <option value="medium">{{ t('settings_page.medium') }}</option>
        <option value="hard">{{ t('settings_page.hard') }}</option>
      </select>
    </label>

    <!-- Language -->
    <label class="block">
      <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('settings_page.language') }}</span>
      <select v-model="lang" class="field">
        <option value="en">{{ t('languages.en') }}</option>
        <option value="zh">{{ t('languages.zh') }}</option>
        <option value="ja">{{ t('languages.ja') }}</option>
        <option value="ko">{{ t('languages.ko') }}</option>
      </select>
    </label>

    <!-- Knowledge point / section scope -->
    <div class="space-y-2">
      <div class="flex items-center justify-between gap-2">
        <span class="t-caption-1 text-[var(--label-2)]">{{ t('quiz.focus_topics') }}</span>
        <button
          class="btn btn--plain btn--sm"
          :disabled="extractingTopics || !notePath || !llmConfigured"
          data-testid="ai-extract-topics"
          @click="extractTopicsWithAi"
        >
          {{ extractingTopics ? t('quiz.extracting_topics') : t('quiz.ai_extract_topics') }}
        </button>
      </div>
      <input
        v-model="topicInstruction"
        class="field w-full"
        :placeholder="t('quiz.topic_instruction_placeholder')"
        :aria-label="t('quiz.topic_instruction_label')"
        data-testid="topic-instruction"
      />
      <div v-if="detectedTopics.length > 0" class="flex flex-wrap gap-1.5 max-h-28 overflow-y-auto">
        <button
          class="chip"
          :aria-pressed="selectedTopics.length === 0"
          data-testid="topic-all"
          @click="selectedTopics = []"
        >
          {{ t('quiz.focus_topics_all') }}
        </button>
        <button
          v-for="point in detectedTopics"
          :key="point"
          class="chip"
          :aria-pressed="selectedTopics.includes(point)"
          :data-testid="'topic-' + point"
          @click="toggleTopic(point)"
        >
          {{ point }}
        </button>
      </div>
      <p v-else class="t-caption-2 text-[var(--label-3)]" data-testid="topics-empty">
        {{ t('quiz.topics_no_headings') }}
      </p>
      <p
        v-if="topicStatus"
        :role="topicError ? 'alert' : 'status'"
        class="t-caption-2"
        :class="topicError ? 'text-[var(--color-error)]' : 'text-[var(--label-3)]'"
        data-testid="topics-status"
      >
        {{ topicStatus }}
      </p>
      <input
        v-model="customTopics"
        class="field w-full"
        :placeholder="t('quiz.custom_topic_placeholder')"
        :aria-label="t('quiz.custom_topic_label')"
        data-testid="custom-topics"
      />
      <p class="t-caption-2 text-[var(--label-3)]">{{ t('quiz.focus_topics_hint') }}</p>
    </div>

    <!-- Generate button -->
    <button
      class="btn btn--prominent btn--block"
      :disabled="quizStore.isGenerating || !notePath || !llmConfigured"
      data-testid="generate-quiz"
      @click="handleGenerate"
    >
      {{ generatingLabel }}
    </button>

    <p v-if="!notePath" class="t-caption-1 text-[var(--label-3)] text-center">{{ t('reader.no_file') }}</p>

    <p v-else-if="llmMissing" class="t-caption-1 text-[var(--color-warning)] text-center">
      {{ t('quiz.llm_not_configured') }}
    </p>

    <div v-if="quizStore.error" role="alert" class="rounded-[var(--radius-md)] bg-[var(--tint-error)] p-3">
      <p class="t-caption-1 font-semibold text-[var(--color-error)]">{{ t('common.error') }}</p>
      <p class="mt-1 t-caption-1 leading-relaxed text-[var(--label-2)]">
        {{ quizStore.error }}
      </p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch } from 'vue';
import { useQuizStore } from '@/stores/quiz';
import { useSettingsStore } from '@/stores/settings';
import { useExplorerStore } from '@/stores/explorer';
import { useReaderStore } from '@/stores/reader';
import { useMistakeStore } from '@/stores/mistakes';
import { useI18n } from '@/composables/useI18n';
import ModeToggle from './ModeToggle.vue';
import type { QuizMode } from '@/stores/quiz';
import type { QuestionType, QuizDifficulty, QuizLanguage } from '@/types/quiz';
import { extractKnowledgePoints } from '@/services/quiz';
import { extractHeadingTopics } from '@/utils/markdown';

const quizStore = useQuizStore();
const { t } = useI18n();
const settingsStore = useSettingsStore();
const explorerStore = useExplorerStore();
const readerStore = useReaderStore();
const mistakeStore = useMistakeStore();

const mode = ref<QuizMode>('basic');
const selectedTypes = ref<QuestionType[]>([]);
const count = ref(5);
const difficulty = ref<QuizDifficulty>('medium');
const lang = ref<QuizLanguage>('zh');
const selectedTopics = ref<string[]>([]);
const customTopics = ref('');
const topicInstruction = ref('');
const aiTopics = ref<string[]>([]);
const topicsSource = ref<'headings' | 'ai'>('headings');
const extractingTopics = ref(false);
const topicError = ref<string | null>(null);

const notePath = ref<string | null>(null);

/** Local heading candidates; AI results replace them after the learner asks. */
const headingTopics = computed(() => extractHeadingTopics(readerStore.currentNote?.content ?? ''));
const detectedTopics = computed(() =>
  topicsSource.value === 'ai' && aiTopics.value.length > 0 ? aiTopics.value : headingTopics.value
);

const topicStatus = computed(() => {
  if (topicError.value) return topicError.value;
  if (topicsSource.value === 'ai' && aiTopics.value.length > 0) {
    return t('quiz.topics_from_ai', { count: aiTopics.value.length });
  }
  const count = headingTopics.value.length;
  if (count > 0) return t('quiz.topics_from_headings', { count });
  return '';
});

const focusTopics = computed(() => {
  const custom = customTopics.value
    .split(/[,，、;\n]/)
    .map((value) => value.trim())
    .filter(Boolean);
  return Array.from(new Set([...selectedTopics.value, ...custom]));
});

function toggleTopic(point: string) {
  const index = selectedTopics.value.indexOf(point);
  if (index >= 0) {
    selectedTopics.value.splice(index, 1);
  } else {
    selectedTopics.value.push(point);
  }
}

async function extractTopicsWithAi() {
  if (!notePath.value || extractingTopics.value) return;
  extractingTopics.value = true;
  topicError.value = null;
  try {
    const topics = await extractKnowledgePoints(notePath.value, topicInstruction.value);
    if (topics.length === 0) {
      topicError.value = t('quiz.topics_ai_empty');
      return;
    }
    aiTopics.value = topics;
    topicsSource.value = 'ai';
    // Keep selections that still exist; drop stale heading selections.
    selectedTopics.value = selectedTopics.value.filter((topic) => topics.includes(topic));
  } catch (error) {
    topicError.value = error instanceof Error ? error.message : String(error);
  } finally {
    extractingTopics.value = false;
  }
}

/** Preflight: refuse to start a generation with no endpoint to send it to. */
const llmConfigured = computed(() => settingsStore.settings.llm.base_url.trim().length > 0);
const llmMissing = computed(() => !quizStore.isGenerating && !llmConfigured.value);
const fallbackQuestionTypes: QuestionType[] = ['single', 'short'];
const supportedQuestionTypes: QuestionType[] = ['single', 'multiple', 'short'];
const supportedLanguages: QuizLanguage[] = ['zh', 'en', 'ja', 'ko'];
const supportedDifficulties: QuizDifficulty[] = ['easy', 'medium', 'hard'];
const fallbackQuestionCount = 5;
const minQuestionCount = 1;
const maxQuestionCount = 20;

const generatingLabel = computed(() => {
  if (!quizStore.isGenerating) return t('quiz.start');
  const phase = quizStore.generatingPhase;
  if (phase === 'requesting_model') return t('quiz.phase_requesting');
  if (phase === 'parsing_response') return t('quiz.phase_parsing');
  return t('quiz.generating');
});

const questionTypes = computed(() => [
  { value: 'single' as QuestionType, label: t('settings_page.single_choice') },
  { value: 'multiple' as QuestionType, label: t('settings_page.multiple_choice') },
  { value: 'short' as QuestionType, label: t('settings_page.short_answer') },
]);

function toggleType(type: QuestionType) {
  const idx = selectedTypes.value.indexOf(type);
  if (idx >= 0) {
    if (selectedTypes.value.length > 1) {
      selectedTypes.value.splice(idx, 1);
    }
  } else {
    selectedTypes.value.push(type);
  }
}

async function handleGenerate() {
  if (!notePath.value || quizStore.isGenerating) return;
  quizStore.reset();
  quizStore.setMode(mode.value);
  mistakeStore.clearSaveState();

  await quizStore.startQuiz(
    {
      path: notePath.value,
      types: [...selectedTypes.value],
      count: count.value,
      difficulty: difficulty.value,
      lang: lang.value,
      topics: focusTopics.value,
    },
    readerStore.currentNote?.title ?? null
  );
}

watch(
  () => explorerStore.selectedPath,
  (path) => {
    if (path !== notePath.value) {
      selectedTopics.value = [];
      customTopics.value = '';
      topicInstruction.value = '';
      aiTopics.value = [];
      topicsSource.value = 'headings';
      topicError.value = null;
    }
    notePath.value = path;
  },
  { immediate: true }
);

let lastQuizDefaultsSignature = '';
watch(
  () => settingsStore.settings.quiz,
  (defaults) => {
    // Apply defaults only when their values actually change. A settings save
    // replaces the object while preserving values; that must not reset the
    // learner's in-progress choices in this panel.
    const signature = JSON.stringify(defaults);
    if (signature === lastQuizDefaultsSignature) return;
    lastQuizDefaultsSignature = signature;
    mode.value = defaults.default_mode === 'advanced' ? 'advanced' : 'basic';
    selectedTypes.value = normalizeQuestionTypes(defaults.default_types);
    count.value = normalizeCount(defaults.default_count);
    lang.value = normalizeLanguage(defaults.default_language);
    difficulty.value = normalizeDifficulty(defaults.default_difficulty);
  },
  { immediate: true, deep: true }
);

function normalizeQuestionTypes(types: unknown): QuestionType[] {
  if (!Array.isArray(types)) return [...fallbackQuestionTypes];
  const filtered = types.filter((type): type is QuestionType => supportedQuestionTypes.includes(type as QuestionType));
  return filtered.length > 0 ? filtered : [...fallbackQuestionTypes];
}

function normalizeLanguage(value: string): QuizLanguage {
  return supportedLanguages.includes(value as QuizLanguage) ? (value as QuizLanguage) : 'zh';
}

function normalizeDifficulty(value: string): QuizDifficulty {
  return supportedDifficulties.includes(value as QuizDifficulty) ? (value as QuizDifficulty) : 'medium';
}

function normalizeCount(value: number): number {
  return Number.isInteger(value) && value >= minQuestionCount && value <= maxQuestionCount
    ? value
    : fallbackQuestionCount;
}
</script>
