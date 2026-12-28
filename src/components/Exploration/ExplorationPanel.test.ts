import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { describe, expect, it, vi } from 'vitest';
import ExplorationPanel from './ExplorationPanel.vue';
import { useExplorationStore } from '@/stores/exploration';
import type { ExplorationSession } from '@/types/exploration';

vi.mock('@/composables/useI18n', () => ({
  useI18n: () => ({
    t: (key: string) => key,
  }),
}));

function session(whiteboard: ExplorationSession['groups'][number]['whiteboard']): ExplorationSession {
  return {
    id: 's1',
    title: 'Session',
    format_version: 1,
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    status: 'active',
    origin: { kind: 'new' },
    baseline: 50,
    source_paths: ['a.md'],
    graph: { concepts: [], domains: [], root_order: [], domains_confirmed: true },
    groups: [
      {
        concept_id: 'c1',
        question: { prompt_md: 'Why?', hint_used: false },
        answer: 'Because.',
        result: null,
        whiteboard,
        covered_after: [],
      },
    ],
    active_group: 1,
    completed_early: false,
  };
}

describe('ExplorationPanel', () => {
  it('renders whiteboard blocks from the current step', () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const store = useExplorationStore();
    store.session = session({
      id: 'wb1',
      concept_id: 'c1',
      title: 'Board',
      blocks: [
        { type: 'markdown', md: 'Snapshot text.' },
        {
          type: 'viz',
          viz: { kind: 'stepper', title: 'Steps', steps: [{ title: 's1', md: 'one' }] },
        },
      ],
      group_index: 0,
    });

    const wrapper = mount(ExplorationPanel, { global: { plugins: [pinia] } });

    expect(wrapper.text()).toContain('Board');
    expect(wrapper.text()).toContain('Snapshot text.');
    expect(wrapper.find('[data-testid="whiteboard-blocks"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="viz-stepper"]').exists()).toBe(true);
  });

  it('renders legacy content_md whiteboards as a single markdown block', () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const store = useExplorationStore();
    store.session = session({
      id: 'wb1',
      concept_id: 'c1',
      title: '',
      content_md: '| a | b |',
      group_index: 0,
    });

    const wrapper = mount(ExplorationPanel, { global: { plugins: [pinia] } });

    expect(wrapper.text()).toContain('| a | b |');
  });

  it('shows the empty state when there is no whiteboard', () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const store = useExplorationStore();
    store.session = session(null);

    const wrapper = mount(ExplorationPanel, { global: { plugins: [pinia] } });

    expect(wrapper.text()).toContain('exploration.whiteboard_empty');
  });
});
