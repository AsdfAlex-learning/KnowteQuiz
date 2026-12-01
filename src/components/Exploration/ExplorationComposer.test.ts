import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import ExplorationComposer from './ExplorationComposer.vue';
import { useExplorationStore } from '@/stores/exploration';

describe('ExplorationComposer', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('does not submit an IME composition on Enter', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const store = useExplorationStore();
    const answer = vi.spyOn(store, 'answer').mockResolvedValue(true);
    const wrapper = mount(ExplorationComposer, {
      props: { busy: false },
      global: { plugins: [pinia] },
    });
    const textarea = wrapper.find('textarea');
    await textarea.setValue('Because.');

    await textarea.trigger('keydown', { key: 'Enter', isComposing: true, keyCode: 229 });
    expect(answer).not.toHaveBeenCalled();

    await textarea.trigger('keydown', { key: 'Enter', isComposing: false });
    expect(answer).toHaveBeenCalledWith('Because.');
  });
});
