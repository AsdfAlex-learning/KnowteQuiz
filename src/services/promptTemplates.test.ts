import { afterEach, describe, expect, it, vi } from 'vitest';
import { deletePromptTemplateSet, listPromptTemplateSets, savePromptTemplateSet } from './promptTemplates';
import type { PromptTemplateSet } from '../types/promptTemplates';

function mockSet(name = 'my-set'): PromptTemplateSet {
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

describe('promptTemplates service', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('lists template sets from the web endpoint', async () => {
    const fetchMock = vi.fn(async () => ({
      ok: true,
      text: async () => JSON.stringify([{ ...mockSet(), builtin: true, customized: false }]),
    }));
    vi.stubGlobal('fetch', fetchMock);

    const result = await listPromptTemplateSets();

    expect(fetchMock).toHaveBeenCalledWith('/api/prompt-templates');
    expect(result).toHaveLength(1);
    expect(result[0].name).toBe('my-set');
    expect(result[0].builtin).toBe(true);
  });

  it('saves a template set through the web endpoint', async () => {
    const fetchMock = vi.fn(async () => ({
      ok: true,
      text: async () => 'true',
    }));
    vi.stubGlobal('fetch', fetchMock);

    const template = mockSet();
    const result = await savePromptTemplateSet(template);

    expect(result).toBe(true);
    expect(fetchMock).toHaveBeenCalledWith('/api/prompt-templates', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(template),
    });
  });

  it('deletes a template set through the web endpoint', async () => {
    const fetchMock = vi.fn(async () => ({
      ok: true,
      text: async () => 'true',
    }));
    vi.stubGlobal('fetch', fetchMock);

    const result = await deletePromptTemplateSet('my set');

    expect(result).toBe(true);
    expect(fetchMock).toHaveBeenCalledWith('/api/prompt-templates/my%20set', { method: 'DELETE' });
  });

  it('includes response text when saving fails', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({
        ok: false,
        status: 400,
        text: async () => 'Invalid input: Template set name must not be empty',
      }))
    );

    await expect(savePromptTemplateSet(mockSet())).rejects.toThrow(
      'HTTP 400: Invalid input: Template set name must not be empty'
    );
  });
});
