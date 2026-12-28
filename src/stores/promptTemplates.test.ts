import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { usePromptTemplatesStore } from './promptTemplates';
import * as promptTemplatesService from '../services/promptTemplates';
import type { PromptTemplateSet } from '../types/promptTemplates';

vi.mock('../services/promptTemplates', () => ({
  listPromptTemplateSets: vi.fn(),
  savePromptTemplateSet: vi.fn(),
  deletePromptTemplateSet: vi.fn(),
}));

function templateSet(name = 'my-set'): PromptTemplateSet {
  return {
    name,
    label: 'My Set',
    description: 'custom',
    quiz_template: 'quiz',
    diagnosis_initial_template: 'initial',
    diagnosis_followup_template: 'followup',
    diagnosis_report_template: 'report',
    builtin: false,
    customized: false,
  };
}

describe('promptTemplates store', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('loads template sets', async () => {
    vi.mocked(promptTemplatesService.listPromptTemplateSets).mockResolvedValue([templateSet()]);
    const store = usePromptTemplatesStore();

    await store.loadSets();

    expect(store.sets.map((set) => set.name)).toEqual(['my-set']);
    expect(store.loaded).toBe(true);
    expect(store.error).toBeNull();
  });

  it('keeps the error when loading fails', async () => {
    vi.mocked(promptTemplatesService.listPromptTemplateSets).mockRejectedValue(new Error('boom'));
    const store = usePromptTemplatesStore();

    await store.loadSets();

    expect(store.sets).toHaveLength(0);
    expect(store.loaded).toBe(false);
    expect(store.error).toBe('boom');
  });

  it('saves a set and refreshes the list', async () => {
    vi.mocked(promptTemplatesService.savePromptTemplateSet).mockResolvedValue(true);
    vi.mocked(promptTemplatesService.listPromptTemplateSets).mockResolvedValue([templateSet(), templateSet('other')]);
    const store = usePromptTemplatesStore();

    await store.saveSet(templateSet());

    expect(promptTemplatesService.savePromptTemplateSet).toHaveBeenCalledWith(templateSet());
    expect(store.sets).toHaveLength(2);
  });

  it('removes a set and refreshes the list', async () => {
    vi.mocked(promptTemplatesService.deletePromptTemplateSet).mockResolvedValue(true);
    vi.mocked(promptTemplatesService.listPromptTemplateSets).mockResolvedValue([]);
    const store = usePromptTemplatesStore();

    await store.removeSet('my-set');

    expect(promptTemplatesService.deletePromptTemplateSet).toHaveBeenCalledWith('my-set');
    expect(store.sets).toHaveLength(0);
  });
});
