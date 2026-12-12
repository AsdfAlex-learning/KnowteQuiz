import { mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import DiagnosisChat from './DiagnosisChat.vue';

vi.mock('@/composables/useI18n', () => ({
  useI18n: () => ({
    t: (key: string) => key,
  }),
}));

const baseProps = {
  messages: [],
  active: true,
  completed: false,
  finishable: true,
};

describe('DiagnosisChat', () => {
  it('sends a reply on Enter and clears the input', async () => {
    const wrapper = mount(DiagnosisChat, { props: baseProps });
    const input = wrapper.get('input');

    await input.setValue('I confused two definitions.');
    await input.trigger('keydown.enter');

    expect(wrapper.emitted('sendReply')).toEqual([['I confused two definitions.']]);
    expect((input.element as HTMLInputElement).value).toBe('');
  });

  it('ignores Enter while a reply is already being sent', async () => {
    const wrapper = mount(DiagnosisChat, { props: { ...baseProps, submitting: true } });
    const input = wrapper.get('input');

    await input.setValue('I confused two definitions.');
    await input.trigger('keydown.enter');

    expect(wrapper.emitted('sendReply')).toBeUndefined();
    expect((input.element as HTMLInputElement).value).toBe('I confused two definitions.');
  });

  it('disables ending the diagnosis while a backend turn is running', () => {
    const wrapper = mount(DiagnosisChat, { props: { ...baseProps, endDisabled: true } });

    expect(wrapper.get('[data-testid="end-diagnosis"]').attributes('disabled')).toBeDefined();
  });

  it('keeps ending the diagnosis available when nothing is in flight', () => {
    const wrapper = mount(DiagnosisChat, { props: baseProps });

    expect(wrapper.get('[data-testid="end-diagnosis"]').attributes('disabled')).toBeUndefined();
  });
});
