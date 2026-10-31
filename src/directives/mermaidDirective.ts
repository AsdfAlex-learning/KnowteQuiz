import type { ObjectDirective } from 'vue';
import { renderMermaidIn } from '@/utils/mermaidRenderer';

export const vMermaid: ObjectDirective<HTMLElement> = {
  mounted(el) {
    void renderMermaidIn(el);
  },
  updated(el) {
    void renderMermaidIn(el);
  },
};
