import { mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import WhiteboardBlocks from './WhiteboardBlocks.vue';
import type { WhiteboardBlock } from '@/types/whiteboard';

vi.mock('@/composables/useI18n', () => ({
  useI18n: () => ({
    t: (key: string) => key,
  }),
}));

function blocks(): WhiteboardBlock[] {
  return [
    { type: 'markdown', md: 'Plain **text**.' },
    {
      type: 'viz',
      viz: {
        kind: 'function_plot',
        title: 'SHM',
        expression: 'A * sin(x)',
        variables: [{ name: 'A', label: 'Amplitude', min: 0.5, max: 3, step: 0.1, default: 1 }],
      },
    },
    {
      type: 'viz',
      viz: {
        kind: 'stepper',
        title: 'Derivation',
        steps: [
          { title: 'Step 1', md: 'First.' },
          { title: 'Step 2', md: 'Second.' },
        ],
      },
    },
  ];
}

describe('WhiteboardBlocks', () => {
  it('renders markdown, function plot and stepper blocks', () => {
    const wrapper = mount(WhiteboardBlocks, { props: { blocks: blocks() } });

    expect(wrapper.text()).toContain('Plain');
    expect(wrapper.find('[data-testid="viz-function-plot"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="viz-stepper"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="viz-curve"]').exists()).toBe(true);
  });

  it('falls back to a note for unknown viz kinds', () => {
    const wrapper = mount(WhiteboardBlocks, {
      props: {
        blocks: [{ type: 'viz', viz: { kind: 'mystery' } as never }],
      },
    });

    expect(wrapper.find('[data-testid="viz-unsupported"]').exists()).toBe(true);
  });

  it('keeps block identity stable across re-renders', async () => {
    const wrapper = mount(WhiteboardBlocks, { props: { blocks: blocks() } });
    const before = wrapper.find('[data-testid="viz-stepper"]').element;

    // Same block content re-passed (e.g. unrelated parent update) must not
    // remount the viz component and wipe interaction state.
    await wrapper.setProps({ blocks: blocks() });

    expect(wrapper.find('[data-testid="viz-stepper"]').element).toBe(before);
  });
});
