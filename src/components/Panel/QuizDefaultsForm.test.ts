import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { describe, expect, it, vi } from 'vitest';
import QuizDefaultsForm from './QuizDefaultsForm.vue';
import { defaultSettings } from '@/utils/defaults';
import * as promptTemplatesService from '@/services/promptTemplates';
import type { PromptTemplateSet } from '@/types/promptTemplates';

vi.mock('@/composables/useI18n', () => ({
  useI18n: () => ({
    t: (key: string) => {
      const translations: Record<string, string> = {
        'settings_page.quiz_defaults': 'Quiz Defaults',
        'settings_page.language_hint': 'Language',
        'settings_page.question_types': 'Question Types',
        'settings_page.single_choice': 'Single Choice',
        'settings_page.multiple_choice': 'Multiple Choice',
        'settings_page.short_answer': 'Short Answer',
        'settings_page.default_mode': 'Default Mode',
        'settings_page.basic': 'Basic',
        'settings_page.advanced': 'Advanced',
        'settings_page.question_count': 'Count',
        'settings_page.difficulty': 'Difficulty',
        'settings_page.easy': 'Easy',
        'settings_page.medium': 'Medium',
        'settings_page.hard': 'Hard',
      };
      return translations[key] || key;
    },
    locale: { value: 'en' },
    availableLocales: [],
    setLocale: () => {},
  }),
}));

vi.mock('@/services/promptTemplates', () => ({
  listPromptTemplateSets: vi.fn(async () => []),
  savePromptTemplateSet: vi.fn(),
  deletePromptTemplateSet: vi.fn(),
}));

function templateSet(name: string): PromptTemplateSet {
  return {
    name,
    label: name.toUpperCase(),
    description: `${name} description`,
    quiz_template: 'quiz',
    diagnosis_initial_template: 'initial',
    diagnosis_followup_template: 'followup',
    diagnosis_report_template: 'report',
    builtin: name !== 'my-set',
    customized: false,
  };
}

describe('QuizDefaultsForm', () => {
  it('emits default mode changes', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quiz = defaultSettings().quiz;
    const wrapper = mount(QuizDefaultsForm, {
      props: {
        modelValue: quiz,
      },
      global: { plugins: [pinia] },
    });

    const modeSelect = wrapper.find('[data-testid="default-mode"]');
    expect(modeSelect.exists()).toBe(true);

    await modeSelect.setValue('advanced');

    expect(wrapper.emitted('update:modelValue')?.[0]?.[0]).toEqual({
      ...quiz,
      default_mode: 'advanced',
    });
  });

  it('offers loaded template sets in the prompt template select', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    vi.mocked(promptTemplatesService.listPromptTemplateSets).mockResolvedValue([
      templateSet('default'),
      templateSet('my-set'),
    ]);
    const quiz = defaultSettings().quiz;
    const wrapper = mount(QuizDefaultsForm, {
      props: { modelValue: quiz },
      global: { plugins: [pinia] },
    });
    await new Promise((resolve) => setTimeout(resolve, 0));

    const options = wrapper.findAll('[data-testid="prompt-template-select"] option');
    expect(options.map((option) => option.attributes('value'))).toEqual(['default', 'my-set']);
  });

  it('opens the prompt template editor from the manage button', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const quiz = defaultSettings().quiz;
    const wrapper = mount(QuizDefaultsForm, {
      props: { modelValue: quiz },
      attachTo: document.body,
      global: { plugins: [pinia] },
    });

    await wrapper.find('[data-testid="manage-prompt-templates"]').trigger('click');

    expect(document.body.querySelector('[data-testid="prompt-templates-modal"]')).not.toBeNull();
    wrapper.unmount();
  });
});
