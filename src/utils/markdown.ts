import MarkdownIt from 'markdown-it';
import mk from '@traptitech/markdown-it-katex';
import hljs from 'highlight.js/lib/core';
import bash from 'highlight.js/lib/languages/bash';
import c from 'highlight.js/lib/languages/c';
import cpp from 'highlight.js/lib/languages/cpp';
import csharp from 'highlight.js/lib/languages/csharp';
import css from 'highlight.js/lib/languages/css';
import diff from 'highlight.js/lib/languages/diff';
import go from 'highlight.js/lib/languages/go';
import java from 'highlight.js/lib/languages/java';
import javascript from 'highlight.js/lib/languages/javascript';
import json from 'highlight.js/lib/languages/json';
import python from 'highlight.js/lib/languages/python';
import rust from 'highlight.js/lib/languages/rust';
import sql from 'highlight.js/lib/languages/sql';
import typescript from 'highlight.js/lib/languages/typescript';
import xml from 'highlight.js/lib/languages/xml';
import yaml from 'highlight.js/lib/languages/yaml';

import 'katex/dist/katex.min.css';
import { installMermaidFence } from '@/utils/mermaidRenderer';

// Curated language set: the full highlight.js bundle is ~1 MB, while these
// common languages cover reader code blocks at a fraction of the cost.
const highlightLanguages = {
  bash,
  c,
  cpp,
  csharp,
  css,
  diff,
  go,
  java,
  javascript,
  json,
  python,
  rust,
  sql,
  typescript,
  xml,
  yaml,
};

for (const [name, language] of Object.entries(highlightLanguages)) {
  hljs.registerLanguage(name, language);
}

export interface MarkdownOptions {
  html?: boolean;
  xhtmlOut?: boolean;
  breaks?: boolean;
  linkify?: boolean;
  typographer?: boolean;
  katex?: boolean;
  highlight?: boolean;
  /** Wrap recognised code blocks in `<pre class="hljs">` (reader styling) instead of relying on markdown-it's default wrapper. */
  wrapHighlighted?: boolean;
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
  wrapHighlighted: false,
};

const markdownInstances = new Map<string, MarkdownIt>();

/** Build an uncached MarkdownIt with katex + mermaid installed. Callers that need per-instance mutations (heading ids, asset rewrites) should use this instead of `getMarkdown_it`. */
export function createMarkdownIt(options: MarkdownOptions = {}): MarkdownIt {
  const resolvedOptions = resolveMarkdownOptions(options);
  const { escapeHtml } = new MarkdownIt().utils;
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
              const highlighted = hljs.highlight(str, { language: langLower }).value;
              return resolvedOptions.wrapHighlighted
                ? `<pre class="hljs"><code>${highlighted}</code></pre>`
                : highlighted;
            } catch {
              // fallback to plain text
            }
          }
          return resolvedOptions.wrapHighlighted ? `<pre class="hljs"><code>${escapeHtml(str)}</code></pre>` : '';
        }
      : undefined,
  });

  const defaultLinkOpen = md.renderer.rules.link_open;
  md.renderer.rules.link_open = (tokens, idx, options, env, self) => {
    const href = tokens[idx].attrGet('href') ?? '';
    if (/^https?:\/\//i.test(href)) {
      tokens[idx].attrSet('target', '_blank');
      tokens[idx].attrSet('rel', 'noopener noreferrer');
    }
    return defaultLinkOpen ? defaultLinkOpen(tokens, idx, options, env, self) : self.renderToken(tokens, idx, options);
  };

  if (resolvedOptions.katex) {
    md.use(mk, {
      throwOnError: false,
      errorColor: '#cc0000',
    });
  }

  installMermaidFence(md);

  return md;
}

export function getMarkdown_it(options: MarkdownOptions = {}): MarkdownIt {
  const resolvedOptions = resolveMarkdownOptions(options);
  const cacheKey = JSON.stringify(resolvedOptions);
  const cached = markdownInstances.get(cacheKey);
  if (cached) return cached;

  const md = createMarkdownIt(options);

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

const GENERIC_TOPIC_HEADINGS = new Set([
  '目录',
  '前言',
  '序言',
  '练习',
  '习题',
  '参考答案',
  '答案',
  '附录',
  '参考文献',
  'contents',
  'table of contents',
  'preface',
  'exercises',
  'answers',
  'references',
  'appendix',
]);

function cleanHeadingTopic(text: string): string {
  return text
    .replace(/[*_`]/g, '')
    .replace(/^\s*(?:第[一二三四五六七八九十百\d]+[章节部分]\s*[:：.、．]?)\s*/, '')
    .replace(/^\s*(?:[（(][一二三四五六七八九十百\d]+[）)]|[一二三四五六七八九十百]+[、.．)）])\s*/, '')
    .replace(/^\s*\d+(?:\.\d+)+\s+/, '')
    .replace(/^\s*\d+(?:\.\d+)*[、.．)）]\s*/, '')
    .trim();
}

/**
 * Local knowledge-point candidates derived from Markdown headings.
 *
 * Prefer H2-H4 (H1 is usually the note title), clean numbering/markup, skip
 * purely structural headings, dedupe and cap the list. Callers show these as
 * selectable chips for confirmation; the LLM fallback handles notes whose
 * headings are missing or unsuitable.
 */
export function extractHeadingTopics(content: string, limit = 30): string[] {
  const headings = extractHeadings(content);
  const preferred = headings.filter((heading) => heading.level >= 2 && heading.level <= 4);
  const source = preferred.length > 0 ? preferred : headings.filter((heading) => heading.level <= 3);
  const seen = new Set<string>();
  const topics: string[] = [];
  for (const heading of source) {
    const text = cleanHeadingTopic(heading.text);
    if (!text) continue;
    const key = text.toLowerCase();
    if (GENERIC_TOPIC_HEADINGS.has(key) || seen.has(key)) continue;
    seen.add(key);
    topics.push(text);
    if (topics.length >= limit) break;
  }
  return topics;
}

function baseHeadingId(text: string): string {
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
    wrapHighlighted: options.wrapHighlighted ?? defaultOptions.wrapHighlighted,
  };
}
