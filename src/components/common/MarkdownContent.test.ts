import { mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import MarkdownContent from './MarkdownContent.vue';

const mermaidMock = vi.hoisted(() => ({
  initialize: vi.fn(),
  render: vi.fn(),
}));

vi.mock('mermaid', () => ({ default: mermaidMock }));

describe('MarkdownContent', () => {
  it('renders markdown, escapes raw html, and applies the quiz-md class', () => {
    mermaidMock.render.mockResolvedValue({ svg: '<svg></svg>' });
    const wrapper = mount(MarkdownContent, {
      props: { content: '**Bold** and <img src=x>' },
    });

    expect(wrapper.classes()).toContain('quiz-md');
    expect(wrapper.html()).toContain('<strong>Bold</strong>');
    expect(wrapper.html()).toContain('&lt;img');
    expect(wrapper.find('img').exists()).toBe(false);
  });

  it('upgrades mermaid fences through the v-mermaid directive', async () => {
    mermaidMock.render.mockReset();
    mermaidMock.render.mockResolvedValue({ svg: '<svg data-testid="diagram"></svg>' });
    const wrapper = mount(MarkdownContent, {
      props: { content: ['```mermaid', 'graph TD; A-->B', '```'].join('\n') },
    });

    await vi.waitFor(() => {
      expect(wrapper.find('[data-mermaid-output] svg').exists()).toBe(true);
    });
    expect(mermaidMock.render).toHaveBeenCalledWith(expect.stringMatching(/^mermaid-\d+$/), 'graph TD; A-->B');
  });
});
