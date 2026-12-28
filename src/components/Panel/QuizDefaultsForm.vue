<template>
  <div class="space-y-4">
    <h3 class="t-caption-1 font-semibold text-[var(--label-2)] px-1">
      {{ t('settings_page.quiz_defaults') }}
    </h3>

    <div class="space-y-3">
      <label class="block">
        <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('settings_page.language_hint') }}</span>
        <select
          :value="modelValue.prompt_template"
          class="field w-full"
          data-testid="prompt-template-select"
          @change="update('prompt_template', ($event.target as HTMLSelectElement).value)"
        >
          <option v-for="tmpl in templates" :key="tmpl.name" :value="tmpl.name" :title="tmpl.description">
            {{ tmpl.label }}
          </option>
        </select>
        <div class="flex items-start justify-between gap-2 mt-1">
          <span v-if="selectedTemplate" class="t-caption-2 text-[var(--label-3)] flex-1">{{
            selectedTemplate.description
          }}</span>
          <button
            class="btn btn--plain btn--sm shrink-0"
            data-testid="manage-prompt-templates"
            @click="showTemplateEditor = true"
          >
            {{ t('prompt_templates.manage') }}
          </button>
        </div>
        <p v-if="templatesError" role="alert" class="t-caption-1 text-[var(--color-warning)] mt-1">
          {{ t('settings_page.templates_load_error') }}: {{ templatesError }}
        </p>
      </label>

      <PromptTemplatesModal v-model="showTemplateEditor" />

      <div>
        <span class="t-caption-1 text-[var(--label-2)] mb-1.5 block">{{ t('settings_page.question_types') }}</span>
        <div class="flex flex-wrap gap-2">
          <button
            v-for="qt in questionTypes"
            :key="qt.value"
            class="chip"
            :aria-pressed="modelValue.default_types.includes(qt.value)"
            @click="toggleType(qt.value)"
          >
            {{ qt.label }}
          </button>
        </div>
      </div>

      <label class="block">
        <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('settings_page.default_mode') }}</span>
        <select
          :value="modelValue.default_mode"
          class="field w-full"
          data-testid="default-mode"
          @change="update('default_mode', ($event.target as HTMLSelectElement).value)"
        >
          <option value="basic">{{ t('settings_page.basic') }}</option>
          <option value="advanced">{{ t('settings_page.advanced') }}</option>
        </select>
      </label>

      <label class="block">
        <span class="t-caption-1 text-[var(--label-2)] mb-1 flex justify-between">
          {{ t('settings_page.question_count') }}
          <span class="text-[var(--label)] tabular-nums">{{ modelValue.default_count }}</span>
        </span>
        <input
          :value="modelValue.default_count"
          type="range"
          min="1"
          max="20"
          step="1"
          class="w-full"
          @input="update('default_count', Number(($event.target as HTMLInputElement).value))"
        />
      </label>

      <label class="block">
        <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('settings_page.difficulty') }}</span>
        <select
          :value="modelValue.default_difficulty"
          class="field w-full"
          @change="update('default_difficulty', ($event.target as HTMLSelectElement).value as QuizDifficulty)"
        >
          <option value="easy">{{ t('settings_page.easy') }}</option>
          <option value="medium">{{ t('settings_page.medium') }}</option>
          <option value="hard">{{ t('settings_page.hard') }}</option>
        </select>
      </label>
    </div>
  </div>
</template>

<script setup lang="ts">
import type { SettingsQuiz } from '@/types/settings';
import { ref, computed, onMounted } from 'vue';
import { useI18n } from '@/composables/useI18n';
import type { QuestionType, QuizDifficulty } from '@/types/quiz';
import type { PromptTemplateSet } from '@/types/promptTemplates';
import { usePromptTemplatesStore } from '@/stores/promptTemplates';
import PromptTemplatesModal from './PromptTemplatesModal.vue';

const { t } = useI18n();
const templateStore = usePromptTemplatesStore();

const props = defineProps<{
  modelValue: SettingsQuiz;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: SettingsQuiz];
}>();

const showTemplateEditor = ref(false);

/** Minimal fallback so the select stays usable when loading fails. */
const FALLBACK_TEMPLATES: PromptTemplateSet[] = [
  {
    name: 'default',
    label: 'Default',
    description: 'Balanced, comprehensive question generation',
    quiz_template: '',
    diagnosis_initial_template: '',
    diagnosis_followup_template: '',
    diagnosis_report_template: '',
    builtin: true,
    customized: false,
  },
];

const templates = computed(() => (templateStore.sets.length > 0 ? templateStore.sets : FALLBACK_TEMPLATES));
const templatesError = computed(() => templateStore.error);

const selectedTemplate = computed(() => {
  return templates.value.find((tmpl) => tmpl.name === props.modelValue.prompt_template);
});

const questionTypes = computed(() => [
  { value: 'single' as QuestionType, label: t('settings_page.single_choice') },
  { value: 'multiple' as QuestionType, label: t('settings_page.multiple_choice') },
  { value: 'short' as QuestionType, label: t('settings_page.short_answer') },
]);

function toggleType(type: QuestionType) {
  const current = [...props.modelValue.default_types];
  const idx = current.indexOf(type);
  if (idx >= 0) {
    current.splice(idx, 1);
  } else {
    current.push(type);
  }
  if (current.length > 0) {
    emit('update:modelValue', { ...props.modelValue, default_types: current });
  }
}

function update<K extends keyof SettingsQuiz>(key: K, value: SettingsQuiz[K]) {
  emit('update:modelValue', { ...props.modelValue, [key]: value });
}

onMounted(() => {
  if (!templateStore.loaded) {
    void templateStore.loadSets();
  }
});
</script>
