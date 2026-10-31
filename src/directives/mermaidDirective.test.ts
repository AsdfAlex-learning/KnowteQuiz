import { flushPromises, mount } from '@vue/test-utils';
import { defineComponent, h, nextTick, ref, withDirectives } from 'vue';
import { describe, expect, it, vi } from 'vitest';
import { vMermaid } from './mermaidDirective';
import { renderQuizMarkdown } from '@/utils/markdown';

const mermaidMock = vi.hoisted(() => ({
  initialize: vi.fn(),
  render: vi.fn(),
}));

vi.mock('mermaid', () => ({ default: mermaidMock }));

describe('v-mermaid', () => {
  it('renders on mount and again when v-html content changes', async () => {
    mermaidMock.render.mockResolvedValue({ svg: '<svg data-testid="diagram"></svg>' });
    const html = ref(renderQuizMarkdown('```mermaid\ngraph TD; A-->B\n```'));

    const wrapper = mount(
      defineComponent({
        setup() {
          return () => withDirectives(h('div', { innerHTML: html.value }), [[vMermaid]]);
        },
      }),
      { attachTo: document.body }
    );

    await flushPromises();
    expect(document.body.querySelector('[data-mermaid-output] svg')).not.toBeNull();
    expect(mermaidMock.render).toHaveBeenCalledTimes(1);

    html.value = renderQuizMarkdown('```mermaid\ngraph LR; C-->D\n```');
    await nextTick();
    await flushPromises();

    expect(mermaidMock.render).toHaveBeenCalledTimes(2);
    expect(mermaidMock.render).toHaveBeenLastCalledWith(expect.stringMatching(/^mermaid-\d+$/), 'graph LR; C-->D');

    wrapper.unmount();
  });
});
