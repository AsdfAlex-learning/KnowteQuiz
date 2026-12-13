import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { exportMistakes, loadMistakes, markMistakeReviewed, saveMistake, listPromptTemplates } from './mistake';
import type { MistakeEntry } from '../types/mistake';
import { translate } from '../utils/i18n';

function mockMistake(id = 'm1'): MistakeEntry {
  return {
    id,
    note_path: '/notes/rust.md',
    note_title: 'Rust Ownership',
    question: 'Which statement is correct?',
    user_answer: 'A',
    correct_answer: 'B',
    explanation: 'B is correct.',
    mode: 'basic',
    created_at: '2026-01-01T00:00:00.000Z',
    review_count: 0,
    ease_factor: 2.5,
    interval_days: 0,
  };
}

describe('mistake service', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('saves a mistake through the web endpoint', async () => {
    const fetchMock = vi.fn(async () => ({
      ok: true,
      text: async () => JSON.stringify(mockMistake('m1')),
    }));
    vi.stubGlobal('fetch', fetchMock);

    const entry = mockMistake('m1');
    const result = await saveMistake(entry);

    expect(result.id).toBe('m1');
    expect(fetchMock).toHaveBeenCalledWith('/api/mistakes', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(entry),
    });
  });

  it('includes response text when saving a mistake fails', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({
        ok: false,
        status: 500,
        text: async () => 'Failed to write mistakes.jsonl',
      }))
    );

    await expect(saveMistake(mockMistake())).rejects.toThrow('HTTP 500: Failed to write mistakes.jsonl');
  });

  it('lists prompt templates from the web endpoint', async () => {
    const fetchMock = vi.fn(async () => ({
      ok: true,
      text: async () =>
        JSON.stringify([
          ['default', 'Default', 'Balanced question generation'],
          ['strict', 'Strict', 'Rigorous assessment'],
        ]),
    }));
    vi.stubGlobal('fetch', fetchMock);

    const result = await listPromptTemplates();

    expect(fetchMock).toHaveBeenCalledWith('/api/prompt-templates');
    expect(result).toEqual([
      { name: 'default', label: 'Default', description: 'Balanced question generation' },
      { name: 'strict', label: 'Strict', description: 'Rigorous assessment' },
    ]);
  });

  it('includes response text when listing prompt templates fails', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({
        ok: false,
        status: 500,
        text: async () => 'Templates not found',
      }))
    );

    await expect(listPromptTemplates()).rejects.toThrow('HTTP 500: Templates not found');
  });

  it('passes mistake filters as web query parameters', async () => {
    const fetchMock = vi.fn(async () => ({
      ok: true,
      text: async () => JSON.stringify([]),
    }));
    vi.stubGlobal('fetch', fetchMock);

    await loadMistakes({
      mode: 'advanced',
      note_path: '/notes/rust.md',
      search_text: 'owner',
      blind_spot_tag: 'ownership transfer',
      due_only: true,
      offset: 20,
      limit: 10,
    });

    expect(fetchMock).toHaveBeenCalledWith(
      '/api/mistakes?mode=advanced&note_path=%2Fnotes%2Frust.md&search_text=owner&blind_spot_tag=ownership+transfer&due_only=true&offset=20&limit=10'
    );
  });

  it('keeps due_only=false in the query so an explicit false is not dropped', async () => {
    const fetchMock = vi.fn(async () => ({
      ok: true,
      text: async () => JSON.stringify([]),
    }));
    vi.stubGlobal('fetch', fetchMock);

    await loadMistakes({ due_only: false });

    expect(fetchMock).toHaveBeenCalledWith('/api/mistakes?due_only=false');
  });

  it('includes response text when loading mistakes fails', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({
        ok: false,
        status: 500,
        text: async () => 'Failed to parse mistakes.json',
      }))
    );

    await expect(loadMistakes()).rejects.toThrow('Failed to parse mistakes.json');
  });

  it('marks a mistake reviewed through the web endpoint', async () => {
    const fetchMock = vi.fn(async () => ({
      ok: true,
      text: async () => JSON.stringify(true),
    }));
    vi.stubGlobal('fetch', fetchMock);

    const result = await markMistakeReviewed('m1', 2);

    expect(result).toBe(true);
    expect(fetchMock).toHaveBeenCalledWith('/api/mistakes/review', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ mistake_id: 'm1', quality: 2 }),
    });
  });
});

describe('export mistakes service', () => {
  let createObjectURL: ReturnType<typeof vi.fn>;
  let revokeObjectURL: ReturnType<typeof vi.fn>;
  let appendChild: ReturnType<typeof vi.fn>;
  let removeChild: ReturnType<typeof vi.fn>;
  let clickSpy: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    createObjectURL = vi.fn(() => 'blob:mock');
    revokeObjectURL = vi.fn();
    clickSpy = vi.fn();
    appendChild = vi.fn();
    removeChild = vi.fn();

    vi.stubGlobal('URL', { ...URL, createObjectURL, revokeObjectURL });
    vi.stubGlobal('document', {
      createElement: vi.fn(() => ({
        href: '',
        download: '',
        click: clickSpy,
      })),
      body: {
        appendChild,
        removeChild,
      },
    });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('loads all mistakes without pagination when exporting as JSON', async () => {
    const fetchMock = vi.fn(async () => ({
      ok: true,
      text: async () => JSON.stringify([mockMistake('m1'), mockMistake('m2')]),
    }));
    vi.stubGlobal('fetch', fetchMock);

    await exportMistakes('json');

    expect(fetchMock).toHaveBeenCalledWith('/api/mistakes');
    expect(createObjectURL).toHaveBeenCalled();
    const blob: Blob = createObjectURL.mock.calls[0][0];
    const content = await blob.text();
    const parsed = JSON.parse(content);
    expect(parsed).toHaveLength(2);
    expect(parsed[0].id).toBe('m1');
    expect(parsed[1].id).toBe('m2');
  });

  it('triggers a browser download with the correct JSON filename', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({
        ok: true,
        text: async () => JSON.stringify([mockMistake()]),
      }))
    );
    vi.useFakeTimers();
    vi.setSystemTime(new Date('2026-06-21'));

    await exportMistakes('json');

    expect(clickSpy).toHaveBeenCalled();
    vi.useRealTimers();
  });

  it('exports mistakes as formatted Markdown', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({
        ok: true,
        text: async () => JSON.stringify([mockMistake('m1')]),
      }))
    );

    await exportMistakes('markdown');

    const blob: Blob = createObjectURL.mock.calls[0][0];
    const content = await blob.text();
    expect(content).toContain('# KnowteQuiz Mistake Export');
    expect(content).toContain('## 1. Which statement is correct?');
    expect(content).toContain('- **Note**: `/notes/rust.md`');
  });

  it('includes diagnosis level in markdown export for advanced mistakes', async () => {
    const adv = mockMistake('adv');
    adv.mode = 'advanced';
    adv.user_reasoning = 'I thought A was right because...';
    adv.diagnosis = {
      rounds: 2,
      conversation: [],
      final_report: {
        summary: '',
        blind_spots: [],
        overall_level: 'Intermediate',
        next_steps: [],
      },
    };
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({
        ok: true,
        text: async () => JSON.stringify([adv]),
      }))
    );

    await exportMistakes('markdown');

    const blob: Blob = createObjectURL.mock.calls[0][0];
    const content = await blob.text();
    expect(content).toContain('- **Your Reasoning**: I thought A was right because...');
    expect(content).toContain('- **Diagnosis Level**: Intermediate');
  });

  it('rejects with an error when there are no mistakes to export', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({
        ok: true,
        text: async () => JSON.stringify([]),
      }))
    );

    await expect(exportMistakes('json')).rejects.toThrow(
      translate('mistakes.nothing_to_export', 'No mistakes to export')
    );
    expect(createObjectURL).not.toHaveBeenCalled();
  });

  it('propagates load errors when exporting fails', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({
        ok: false,
        status: 500,
        text: async () => 'Corrupt mistakes file',
      }))
    );

    await expect(exportMistakes('json')).rejects.toThrow('Corrupt mistakes file');
  });
});
