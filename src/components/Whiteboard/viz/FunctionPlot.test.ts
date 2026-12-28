import { mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import FunctionPlot from './FunctionPlot.vue';
import type { FunctionPlotSpec } from '@/types/whiteboard';

vi.mock('@/composables/useI18n', () => ({
  useI18n: () => ({
    t: (key: string) => key,
  }),
}));

function spec(overrides: Partial<FunctionPlotSpec> = {}): FunctionPlotSpec {
  return {
    kind: 'function_plot',
    title: 'SHM',
    expression: 'A * sin(x)',
    variables: [{ name: 'A', label: 'Amplitude', min: 0.5, max: 3, step: 0.1, default: 1 }],
    ...overrides,
  };
}

describe('FunctionPlot', () => {
  it('renders a curve and one slider per variable', () => {
    const wrapper = mount(FunctionPlot, { props: { spec: spec() } });

    expect(wrapper.find('[data-testid="viz-curve"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="viz-slider-A"]').exists()).toBe(true);
    expect(wrapper.text()).toContain('Amplitude');
  });

  it('resamples the curve when a slider moves', async () => {
    const wrapper = mount(FunctionPlot, { props: { spec: spec() } });
    const before = wrapper.find('[data-testid="viz-curve"]').attributes('points');

    const slider = wrapper.find('[data-testid="viz-slider-A"]');
    await slider.setValue('3');

    const after = wrapper.find('[data-testid="viz-curve"]').attributes('points');
    expect(after).not.toBe(before);
  });

  it('shows an error instead of a plot for a hostile expression', () => {
    const wrapper = mount(FunctionPlot, {
      props: { spec: spec({ expression: 'x; alert(1)' }) },
    });

    expect(wrapper.find('[data-testid="viz-error"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="viz-curve"]').exists()).toBe(false);
  });

  it('uses the provided x range and renders annotations', () => {
    const wrapper = mount(FunctionPlot, {
      props: {
        spec: spec({
          x_range: [0, 3.14],
          annotations: [{ x: 1.57, text: 'peak' }],
        }),
      },
    });

    expect(wrapper.text()).toContain('peak');
    expect(wrapper.find('[data-testid="viz-curve"]').exists()).toBe(true);
  });
});
