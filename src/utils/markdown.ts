import MarkdownIt from 'markdown-it';
import mk from '@traptitech/markdown-it-katex';
import hljs from 'highlight.js';

import 'katex/dist/katex.min.css';
import { installMermaidFence } from '@/utils/mermaidRenderer';

export interface MarkdownOptions {
  html?: boolean;
  xhtmlOut?: boolean;
  breaks?: boolean;
  linkify?: boolean;
  typographer?: boolean;
  katex?: boolean;
  highlight?: boolean;
}

type ResolvedMarkdownOptions = Required<MarkdownOptions>;

const defaultOptions: ResolvedMarkdownOptions = {
  html: false,
  xhtmlOut: false,
  breaks: true,
  linkify: true,
  typographer: true,
  katex: true,
  highlight: true,
};

const markdownInstances = new Map<string, MarkdownIt>();

export function getMarkdown_it(options: MarkdownOptions = {}): MarkdownIt {
  const resolvedOptions = resolveMarkdownOptions(options);
  const cacheKey = JSON.stringify(resolvedOptions);
  const cached = markdownInstances.get(cacheKey);
  if (cached) return cached;

  const md = new MarkdownIt({
    html: resolvedOptions.html,
    xhtmlOut: resolvedOptions.xhtmlOut,
    breaks: resolvedOptions.breaks,
    linkify: resolvedOptions.linkify,
    typographer: resolvedOptions.typographer,
    highlight: resolvedOptions.highlight
      ? (str: string, lang: string) => {
          const langLower = lang.toLowerCase();
          if (langLower && hljs.getLanguage(langLower)) {
            try {
              return hljs.highlight(str, { language: langLower }).value;
            } catch {
              // fallback to plain text
            }
          }
          return '';
        }
      : undefined,
  });

  if (resolvedOptions.katex) {
    md.use(mk, {
      throwOnError: false,
      errorColor: '#cc0000',
    });
  }

  installMermaidFence(md);

  markdownInstances.set(cacheKey, md);
  return md;
}

export function renderMarkdownWithFallback(content: string, render: (source: string) => string): string {
  try {
    return render(content);
  } catch {
    return `<pre class="markdown-render-fallback"><code>${escapeHtml(content)}</code></pre>`;
  }
}

// Quiz questions/options/explanations come from LLM output: raw HTML must
// render as text, inline math is common, and code highlighting is unnecessary.
const quizMarkdownOptions: MarkdownOptions = {
  html: false,
  katex: true,
  highlight: false,
  breaks: true,
};

export function renderQuizMarkdown(content: string): string {
  return renderMarkdownWithFallback(content, (source) => getMarkdown_it(quizMarkdownOptions).render(source));
}

export interface TocHeading {
  level: number;
  text: string;
  id: string;
}

export function extractHeadings(content: string): TocHeading[] {
  const headings: TocHeading[] = [];
  const headingRegex = /^ {0,3}(#{1,6})\s+(.+)$/;
  let fenceMarker: string | null = null;
  const headingCounts = new Map<string, number>();

  for (const line of content.split(/\r?\n/)) {
    const fence = line.match(/^ {0,3}(`{3,}|~{3,})/);
    if (fence) {
      const marker = fence[1][0];
      if (!fenceMarker) {
        fenceMarker = marker;
      } else if (fenceMarker === marker) {
        fenceMarker = null;
      }
      continue;
    }
    if (fenceMarker) continue;

    const match = line.match(headingRegex);
    if (!match) continue;
    const level = match[1].length;
    const text = match[2].trim();
    const id = uniqueHeadingId(text, headingCounts);
    headings.push({ level, text, id });
  }

  return headings;
}

export function baseHeadingId(text: string): string {
  return text
    .toLowerCase()
    .replace(/[^\w\u4e00-\u9fff\s-]/g, '')
    .replace(/\s+/g, '-')
    .replace(/-+/g, '-')
    .replace(/^-|-$/g, '');
}

export function uniqueHeadingId(text: string, headingCounts: Map<string, number>): string {
  const baseId = baseHeadingId(text) || 'heading';
  const nextCount = (headingCounts.get(baseId) ?? 0) + 1;
  headingCounts.set(baseId, nextCount);
  return nextCount === 1 ? baseId : `${baseId}-${nextCount}`;
}

function escapeHtml(content: string): string {
  return content
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function resolveMarkdownOptions(options: MarkdownOptions): ResolvedMarkdownOptions {
  return {
    html: options.html ?? defaultOptions.html,
    xhtmlOut: options.xhtmlOut ?? defaultOptions.xhtmlOut,
    breaks: options.breaks ?? defaultOptions.breaks,
    linkify: options.linkify ?? defaultOptions.linkify,
    typographer: options.typographer ?? defaultOptions.typographer,
    katex: options.katex ?? defaultOptions.katex,
    highlight: options.highlight ?? defaultOptions.highlight,
  };
}
