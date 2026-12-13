import { mount } from '@vue/test-utils';
import { nextTick } from 'vue';
import { createPinia, setActivePinia } from 'pinia';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ErrorBook from './ErrorBook.vue';
import MistakeDetail from './MistakeDetail.vue';
import * as mistakeService from '@/services/mistake';
import { useMistakeStore } from '@/stores/mistakes';
import type { MistakeEntry } from '@/types/mistake';

vi.mock('@/services/mistake', () => ({
  loadMistakes: vi.fn(),
  exportMistakes: vi.fn(),
  markMistakeReviewed: vi.fn(),
  saveMistake: vi.fn(),
  listPromptTemplates: vi.fn(),
}));

function mistake(id = 'm1'): MistakeEntry {
  return {
    id,
    note_path: '/notes/rust.md',
    note_title: 'Rust',
    question: 'Which answer is correct?',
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

describe('ErrorBook', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    setActivePinia(createPinia());
    vi.mocked(mistakeService.loadMistakes).mockResolvedValue([]);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.clearAllMocks();
  });

  it('filters mistakes by blind spot tag from the filter bar', async () => {
    const wrapper = mount(ErrorBook, {
      global: {
        plugins: [createPinia()],
        stubs: {
          MistakeItem: true,
          MistakeDetail: true,
        },
      },
    });

    await wrapper.get('input[placeholder="Filter blind spot tag..."]').setValue('ownership');
    await vi.advanceTimersByTimeAsync(250);

    expect(mistakeService.loadMistakes).toHaveBeenLastCalledWith({
      mode: undefined,
      search_text: undefined,
      blind_spot_tag: 'ownership',
      due_only: undefined,
      offset: 0,
      limit: 20,
    });
  });

  it('clears the mode filter when switching to the due filter', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const wrapper = mount(ErrorBook, {
      global: {
        plugins: [pinia],
        stubs: { MistakeItem: true, MistakeDetail: true },
      },
    });
    await vi.advanceTimersByTimeAsync(0);

    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Basic')!
      .trigger('click');
    await vi.advanceTimersByTimeAsync(0);
    await wrapper
      .findAll('button')
      .find((button) => button.text() === 'Due')!
      .trigger('click');
    await vi.advanceTimersByTimeAsync(0);

    expect(mistakeService.loadMistakes).toHaveBeenLastCalledWith(
      expect.objectContaining({ mode: undefined, due_only: true })
    );
  });

  it('keeps an open detail view after a review drops the entry from the due list', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const store = useMistakeStore();
    const entry = mistake('m1');
    entry.next_review_date = '2020-01-01';
    vi.mocked(mistakeService.loadMistakes).mockResolvedValue([entry]);
    vi.mocked(mistakeService.markMistakeReviewed).mockResolvedValue(true);

    const wrapper = mount(ErrorBook, {
      global: {
        plugins: [pinia],
        stubs: { MistakeDetail: true },
      },
    });
    await vi.advanceTimersByTimeAsync(0);

    store.dueFilter = true;
    await wrapper.get('[data-testid="mistake-item"]').trigger('click');
    expect(wrapper.findComponent(MistakeDetail).exists()).toBe(true);

    await store.markReviewed('m1', 3);
    await nextTick();

    expect(store.items).toHaveLength(0);
    expect(wrapper.findComponent(MistakeDetail).exists()).toBe(true);
  });
});
