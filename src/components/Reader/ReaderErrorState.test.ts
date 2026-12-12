import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it } from 'vitest';
import ReaderErrorState from './ReaderErrorState.vue';

describe('ReaderErrorState', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('shows the failure message and retries on demand', async () => {
    const wrapper = mount(ReaderErrorState, {
      props: { message: 'Error: File not found: /notes/missing.md' },
    });

    expect(wrapper.get('[data-testid="reader-error-message"]').text()).toContain('File not found');

    await wrapper.get('[data-testid="reader-error-retry"]').trigger('click');

    expect(wrapper.emitted('retry')).toHaveLength(1);
  });

  it('disables the retry button while a retry is running', async () => {
    const wrapper = mount(ReaderErrorState, {
      props: { message: 'File not found', busy: true },
    });

    const retry = wrapper.get('[data-testid="reader-error-retry"]');
    expect(retry.attributes('disabled')).toBeDefined();

    await retry.trigger('click');

    expect(wrapper.emitted('retry')).toBeUndefined();
  });
});
