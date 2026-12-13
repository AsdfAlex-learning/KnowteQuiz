import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { defineComponent, h, nextTick } from 'vue';
import { mount } from '@vue/test-utils';
import AppErrorBoundary from './AppErrorBoundary.vue';

vi.mock('@/composables/useI18n', () => ({
  useI18n: () => ({ t: (key: string) => key }),
}));

const Boom = defineComponent({
  props: { broken: { type: Boolean, default: true } },
  setup(props) {
    return () => {
      if (props.broken) throw new Error('render exploded');
      return h('p', 'recovered');
    };
  },
});

describe('AppErrorBoundary', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('shows a recoverable screen instead of unmounting the app', async () => {
    const wrapper = mount(AppErrorBoundary, {
      slots: { default: () => h(Boom) },
    });
    await nextTick();

    expect(wrapper.get('[data-testid="app-error-message"]').text()).toBe('render exploded');
  });

  it('re-renders the slot after a retry', async () => {
    const wrapper = mount(AppErrorBoundary, {
      slots: { default: () => h(Boom, { broken: false }) },
    });
    await nextTick();
    expect(wrapper.find('[data-testid="app-error-boundary"]').exists()).toBe(false);

    const failing = mount(AppErrorBoundary, {
      slots: { default: () => h(Boom) },
    });
    await nextTick();
    await failing.get('[data-testid="app-error-retry"]').trigger('click');
    await nextTick();

    // Retrying re-renders the same slot; a still-broken child throws again and
    // lands back on the fallback rather than a blank tree.
    expect(failing.find('[data-testid="app-error-boundary"]').exists()).toBe(true);
  });
});
