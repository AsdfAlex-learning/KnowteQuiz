import { mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import Stepper from './Stepper.vue';
import type { StepperSpec } from '@/types/whiteboard';

vi.mock('@/composables/useI18n', () => ({
  useI18n: () => ({
    t: (key: string) => key,
  }),
}));

function spec(): StepperSpec {
  return {
    kind: 'stepper',
    title: 'Derivation',
    steps: [
      { title: 'Step 1', md: 'First.' },
      { title: 'Step 2', md: 'Second.' },
      { title: 'Step 3', md: 'Third.' },
    ],
  };
}

describe('Stepper', () => {
  it('shows the first step and navigates forward and back', async () => {
    const wrapper = mount(Stepper, { props: { spec: spec() } });

    expect(wrapper.find('[data-testid="viz-step-body"]').text()).toContain('First.');
    expect(wrapper.find('[data-testid="viz-step-prev"]').attributes('disabled')).toBeDefined();

    await wrapper.find('[data-testid="viz-step-next"]').trigger('click');
    expect(wrapper.find('[data-testid="viz-step-body"]').text()).toContain('Second.');

    await wrapper.find('[data-testid="viz-step-next"]').trigger('click');
    expect(wrapper.find('[data-testid="viz-step-body"]').text()).toContain('Third.');
    expect(wrapper.find('[data-testid="viz-step-next"]').attributes('disabled')).toBeDefined();

    await wrapper.find('[data-testid="viz-step-prev"]').trigger('click');
    expect(wrapper.find('[data-testid="viz-step-body"]').text()).toContain('Second.');
  });

  it('restarts from step one when the spec changes', async () => {
    const wrapper = mount(Stepper, { props: { spec: spec() } });
    await wrapper.find('[data-testid="viz-step-next"]').trigger('click');

    await wrapper.setProps({
      spec: { kind: 'stepper', title: 'Other', steps: [{ title: 'A', md: 'Fresh.' }] },
    });

    expect(wrapper.find('[data-testid="viz-step-body"]').text()).toContain('Fresh.');
    expect(wrapper.find('[data-testid="viz-step-prev"]').attributes('disabled')).toBeDefined();
  });
});
