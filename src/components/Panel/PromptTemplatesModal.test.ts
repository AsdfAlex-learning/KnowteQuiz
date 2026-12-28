import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import PromptTemplatesModal from './PromptTemplatesModal.vue';
import * as promptTemplatesService from '@/services/promptTemplates';
import type { PromptTemplateSet } from '@/types/promptTemplates';

vi.mock('@/composables/useI18n', () => ({
  useI18n: () => ({
    t: (key: string) => key,
    locale: { value: 'en' },
    availableLocales: [],
    setLocale: () => {},
  }),
}));

vi.mock('@/services/promptTemplates', () => ({
  listPromptTemplateSets: vi.fn(),
  savePromptTemplateSet: vi.fn(),
  deletePromptTemplateSet: vi.fn(),
}));

function templateSet(name: string, overrides: Partial<PromptTemplateSet> = {}): PromptTemplateSet {
  return {
    name,
    label: `${name} label`,
    description: `${name} description`,
    quiz_template: `quiz of ${name}`,
    diagnosis_initial_template: 'initial',
    diagnosis_followup_template: 'followup',
    diagnosis_report_template: 'report',
    builtin: name !== 'my-set',
    customized: false,
    ...overrides,
  };
}

async function flush() {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

function bodyText(): string {
  return document.body.textContent ?? '';
}

function inputByTestid(id: string): HTMLInputElement {
  const el = document.body.querySelector<HTMLInputElement>(`[data-testid="${id}"]`);
  if (!el) throw new Error(`input not found: ${id}`);
  return el;
}

async function setInput(id: string, value: string) {
  const el = inputByTestid(id);
  el.value = value;
  el.dispatchEvent(new Event('input'));
  await flush();
}

function clickByTestid(id: string) {
  const el = document.body.querySelector<HTMLElement>(`[data-testid="${id}"]`);
  if (!el) throw new Error(`button not found: ${id}`);
  el.click();
}

describe('PromptTemplatesModal', () => {
  let pinia: ReturnType<typeof createPinia>;

  beforeEach(() => {
    pinia = createPinia();
    setActivePinia(pinia);
    vi.clearAllMocks();
    vi.stubGlobal(
      'confirm',
      vi.fn(() => true)
    );
    vi.mocked(promptTemplatesService.listPromptTemplateSets).mockResolvedValue([
      templateSet('default', { customized: true }),
      templateSet('my-set'),
    ]);
    vi.mocked(promptTemplatesService.savePromptTemplateSet).mockResolvedValue(true);
    vi.mocked(promptTemplatesService.deletePromptTemplateSet).mockResolvedValue(true);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    document.body.innerHTML = '';
  });

  function mountModal() {
    return mount(PromptTemplatesModal, {
      props: { modelValue: true },
      attachTo: document.body,
      global: { plugins: [pinia] },
    });
  }

  it('lists template sets and selects the first one on open', async () => {
    mountModal();
    await flush();

    const items = document.body.querySelectorAll('[data-testid="template-set-item"]');
    expect(items.length).toBe(2);
    expect(bodyText()).toContain('prompt_templates.modified');
    const editor = document.body.querySelector<HTMLTextAreaElement>('[data-testid="template-editor-quiz_template"]');
    expect(editor?.value).toBe('quiz of default');
  });

  it('saves edits to a template set and refreshes the list', async () => {
    mountModal();
    await flush();

    await setInput('template-label', 'Edited label');
    clickByTestid('template-save');
    await flush();

    expect(promptTemplatesService.savePromptTemplateSet).toHaveBeenCalledWith(
      expect.objectContaining({ name: 'default', label: 'Edited label' })
    );
    expect(promptTemplatesService.listPromptTemplateSets).toHaveBeenCalledTimes(2);
  });

  it('validates the name when creating a new set', async () => {
    mountModal();
    await flush();

    clickByTestid('template-new');
    await flush();
    clickByTestid('template-save');
    await flush();
    expect(bodyText()).toContain('prompt_templates.error_name_required');

    await setInput('template-name', 'default');
    clickByTestid('template-save');
    await flush();
    expect(bodyText()).toContain('prompt_templates.error_name_taken');
    expect(promptTemplatesService.savePromptTemplateSet).not.toHaveBeenCalled();
  });

  it('creates a new custom set with a fresh name', async () => {
    mountModal();
    await flush();

    clickByTestid('template-new');
    await flush();
    await setInput('template-name', 'mine');
    clickByTestid('template-save');
    await flush();

    expect(promptTemplatesService.savePromptTemplateSet).toHaveBeenCalledWith(
      expect.objectContaining({ name: 'mine', quiz_template: 'quiz of default' })
    );
  });

  it('deletes a custom set after confirmation', async () => {
    mountModal();
    await flush();

    const items = document.body.querySelectorAll<HTMLElement>('[data-testid="template-set-item"]');
    items[1].click();
    await flush();
    expect(inputByTestid('template-name').value).toBe('my-set');

    clickByTestid('template-delete');
    await flush();

    expect(promptTemplatesService.deletePromptTemplateSet).toHaveBeenCalledWith('my-set');
  });

  it('resets a customized built-in instead of deleting it', async () => {
    mountModal();
    await flush();

    expect(inputByTestid('template-name').value).toBe('default');
    expect(document.body.querySelector('[data-testid="template-delete"]')).toBeNull();

    clickByTestid('template-reset');
    await flush();

    expect(promptTemplatesService.deletePromptTemplateSet).toHaveBeenCalledWith('default');
    expect(window.confirm).toHaveBeenCalledWith('prompt_templates.confirm_reset');
  });
});
