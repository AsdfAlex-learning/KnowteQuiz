import type MarkdownIt from 'markdown-it';
import { useI18n } from '@/composables/useI18n';

export type MermaidTheme = 'dark' | 'light';

export const MERMAID_BLOCK_SELECTOR = '[data-mermaid-block]';
const SOURCE_SELECTOR = 'template[data-mermaid-source]';
const OUTPUT_SELECTOR = '[data-mermaid-output]';
const FALLBACK_SELECTOR = '[data-mermaid-fallback]';

interface MermaidApi {
  initialize: (config: Record<string, unknown>) => void;
  render: (id: string, text: string) => Promise<{ svg: string }>;
}

interface RenderState {
  source: string;
  theme: MermaidTheme;
  seq: number;
}

const renderStates = new WeakMap<HTMLElement, RenderState>();
let mermaidLoader: Promise<MermaidApi> | null = null;
let sequence = 0;

// Source lives in <template> so it stays escaped and out of the reader search tree.
export function installMermaidFence(md: MarkdownIt): void {
  const defaultFence = md.renderer.rules.fence;

  md.renderer.rules.fence = (tokens, idx, options, env, self) => {
    const token = tokens[idx];
    const info = token.info ? md.utils.unescapeAll(token.info).trim() : '';
    const language = info.split(/\s+/u)[0]?.toLowerCase() ?? '';

    if (language !== 'mermaid') {
      return defaultFence ? defaultFence(tokens, idx, options, env, self) : self.renderToken(tokens, idx, options);
    }

    return renderMermaidPlaceholder(token.content, (value) => md.utils.escapeHtml(value));
  };
}

function renderMermaidPlaceholder(source: string, escape: (value: string) => string): string {
  const normalized = source.replace(/\r\n?/g, '\n');
  return [
    '<div class="mermaid-block" data-mermaid-block>',
    `<template data-mermaid-source>${escape(normalized)}</template>`,
    '<div class="mermaid-output" data-mermaid-output></div>',
    '<div class="mermaid-fallback" data-mermaid-fallback hidden></div>',
    '</div>',
  ].join('');
}

export function getMermaidTheme(): MermaidTheme {
  return document.documentElement.style.colorScheme === 'light' ? 'light' : 'dark';
}

export async function renderMermaidIn(root: ParentNode, options: { force?: boolean } = {}): Promise<void> {
  const blocks = root.querySelectorAll<HTMLElement>(MERMAID_BLOCK_SELECTOR);
  if (blocks.length === 0) return;

  const theme = getMermaidTheme();
  await Promise.all(Array.from(blocks, (block) => renderMermaidBlock(block, theme, options.force === true)));
}

export async function rerenderMermaidIn(root: ParentNode = document): Promise<void> {
  await renderMermaidIn(root, { force: true });
}

async function renderMermaidBlock(block: HTMLElement, theme: MermaidTheme, force: boolean): Promise<void> {
  const sourceTemplate = block.querySelector<HTMLTemplateElement>(SOURCE_SELECTOR);
  const output = block.querySelector<HTMLElement>(OUTPUT_SELECTOR);
  const fallback = block.querySelector<HTMLElement>(FALLBACK_SELECTOR);
  if (!sourceTemplate || !output) return;

  const source = (sourceTemplate.content.textContent ?? '').trim();
  if (!source) return;

  const previous = renderStates.get(block);
  if (!force && previous && previous.source === source && previous.theme === theme) {
    return;
  }

  const renderSeq = ++sequence;
  renderStates.set(block, { source, theme, seq: renderSeq });
  block.dataset.mermaidState = 'loading';
  output.replaceChildren();
  if (fallback) {
    fallback.hidden = true;
    fallback.replaceChildren();
  }

  try {
    const mermaid = await loadMermaid();
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: 'strict',
      suppressErrorRendering: true,
      theme: theme === 'light' ? 'default' : 'dark',
    });

    const { svg } = await mermaid.render(`mermaid-${renderSeq}`, source);
    if (renderStates.get(block)?.seq !== renderSeq) return;

    output.innerHTML = svg;
    block.dataset.mermaidState = 'rendered';
  } catch {
    if (renderStates.get(block)?.seq !== renderSeq) return;

    output.replaceChildren();
    block.dataset.mermaidState = 'error';
    if (fallback) {
      fallback.replaceChildren(createMermaidFallback(source));
      fallback.hidden = false;
    }
  }
}

async function loadMermaid(): Promise<MermaidApi> {
  if (!mermaidLoader) {
    mermaidLoader = import('mermaid')
      .then((module) => {
        const candidate = (module as { default?: MermaidApi }).default ?? (module as unknown as MermaidApi);
        return candidate;
      })
      .catch((error: unknown) => {
        mermaidLoader = null;
        throw error;
      });
  }
  return mermaidLoader;
}

function createMermaidFallback(source: string): DocumentFragment {
  const fragment = document.createDocumentFragment();

  const message = document.createElement('p');
  message.className = 'mermaid-error';
  message.setAttribute('role', 'alert');
  message.textContent = mermaidErrorLabel();

  const pre = document.createElement('pre');
  pre.className = 'mermaid-fallback-code';
  const code = document.createElement('code');
  code.textContent = source;
  pre.appendChild(code);

  fragment.append(message, pre);
  return fragment;
}

function mermaidErrorLabel(): string {
  try {
    return useI18n().t('common.mermaid_render_failed');
  } catch {
    return 'Diagram failed to render. Showing its source.';
  }
}
