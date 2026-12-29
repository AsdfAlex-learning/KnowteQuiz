import { describe, expect, it, vi } from 'vitest';
import {
  createMarkdownIt,
  extractHeadingTopics,
  extractHeadings,
  renderMarkdownWithFallback,
  renderQuizMarkdown,
} from './markdown';

describe('markdown rendering safety', () => {
  it('returns rendered html when the renderer succeeds', () => {
    expect(renderMarkdownWithFallback('# Title', () => '<h1>Title</h1>')).toBe('<h1>Title</h1>');
  });

  it('falls back to escaped source text when the renderer throws', () => {
    const render = vi.fn(() => {
      throw new Error('broken plugin');
    });

    expect(renderMarkdownWithFallback('<script>alert(1)</script>', render)).toBe(
      '<pre class="markdown-render-fallback"><code>&lt;script&gt;alert(1)&lt;/script&gt;</code></pre>'
    );
  });
});

describe('quiz markdown rendering', () => {
  it('renders emphasis and line breaks but never raw html', () => {
    const html = renderQuizMarkdown('**重要** 概念\n第二条');

    expect(html).toContain('<strong>重要</strong>');
    expect(html).toContain('第二条');
    expect(html).not.toContain('<b>raw</b>');
    expect(renderQuizMarkdown('<b>raw</b>')).toContain('&lt;b&gt;raw&lt;/b&gt;');
  });

  it('renders inline math through katex', () => {
    const html = renderQuizMarkdown('质能方程 $E=mc^2$ 是核心结论');

    expect(html).toContain('katex');
  });

  it('turns mermaid fences into render placeholders', () => {
    const html = renderQuizMarkdown(['```mermaid', 'graph TD; A-->B', '```'].join('\n'));

    expect(html).toContain('data-mermaid-block');
    expect(html).toContain('data-mermaid-source');
    expect(html).not.toContain('<pre><code class="language-mermaid">');
  });
});

describe('createMarkdownIt', () => {
  it('wraps highlighted code blocks when wrapHighlighted is set', () => {
    const md = createMarkdownIt({ highlight: true, wrapHighlighted: true, breaks: false });

    const html = md.render('```python\nprint("hi")\n```');

    expect(html).toContain('<pre class="hljs"><code>');
    expect(html).toContain('hljs-');
  });

  it('highlights the curated language set, including aliases, and falls back for unknown languages', () => {
    const md = createMarkdownIt({ highlight: true, wrapHighlighted: true, breaks: false });

    const rust = md.render('```rust\nfn main() { let x = 1; }\n```');
    expect(rust).toContain('hljs-keyword');

    const js = md.render('```js\nconst a = 1;\n```');
    expect(js).toContain('hljs-keyword');

    const python = md.render('```py\ndef greet(): pass\n```');
    expect(python).toContain('hljs-keyword');

    const unknown = md.render('```notalang\nconst a = 1 < 2;\n```');
    expect(unknown).not.toContain('hljs-');
    expect(unknown).toContain('1 &lt; 2');
  });

  it('escapes unknown languages into the hljs wrapper', () => {
    const md = createMarkdownIt({ highlight: true, wrapHighlighted: true, breaks: false });

    const html = md.render('```notalang\nconst a = 1 < 2;\n```');

    expect(html).toContain('<pre class="hljs"><code>');
    expect(html).toContain('1 &lt; 2');
    expect(html).not.toContain('hljs-');
  });

  it('installs the mermaid fence by default', () => {
    const md = createMarkdownIt({ breaks: false });

    expect(md.render('```mermaid\ngraph TD; A-->B\n```')).toContain('data-mermaid-block');
  });
});

describe('extract headings for TOC', () => {
  it('extracts headings with correct levels and generated ids', () => {
    const content = ['# Introduction', 'Some text', '## Getting Started', '### Installation', '## Conclusion'].join(
      '\n'
    );

    const headings = extractHeadings(content);

    expect(headings).toHaveLength(4);
    expect(headings[0]).toEqual({ level: 1, text: 'Introduction', id: 'introduction' });
    expect(headings[1]).toEqual({ level: 2, text: 'Getting Started', id: 'getting-started' });
    expect(headings[2]).toEqual({ level: 3, text: 'Installation', id: 'installation' });
    expect(headings[3]).toEqual({ level: 2, text: 'Conclusion', id: 'conclusion' });
  });

  it('returns empty array for content without headings', () => {
    expect(extractHeadings('Just some text\nno headings here')).toEqual([]);
  });

  it('handles Chinese headings and generates ids', () => {
    const content = '## 入门指南\n### 安装步骤';
    const headings = extractHeadings(content);

    expect(headings).toHaveLength(2);
    expect(headings[0].id).toBe('入门指南');
    expect(headings[1].id).toBe('安装步骤');
  });

  it('strips special characters from heading ids', () => {
    const content = '## What is Rust?';
    const headings = extractHeadings(content);

    expect(headings[0].id).toBe('what-is-rust');
  });

  it('ignores heading-like lines inside fenced code blocks', () => {
    const content = [
      '# Real Title',
      '```python',
      '# Not a heading',
      'print("hello")',
      '```',
      '## Real Section',
      '~~~sh',
      '### Also not a heading',
      '~~~',
    ].join('\n');

    expect(extractHeadings(content)).toEqual([
      { level: 1, text: 'Real Title', id: 'real-title' },
      { level: 2, text: 'Real Section', id: 'real-section' },
    ]);
  });

  it('allows up to three leading spaces for headings but ignores indented code', () => {
    const content = ['   ## Valid Heading', '    # Indented code'].join('\n');

    expect(extractHeadings(content)).toEqual([{ level: 2, text: 'Valid Heading', id: 'valid-heading' }]);
  });

  it('generates stable unique ids for duplicate headings', () => {
    const content = ['## Overview', 'Some text', '## Overview', '### Overview'].join('\n');

    expect(extractHeadings(content)).toEqual([
      { level: 2, text: 'Overview', id: 'overview' },
      { level: 2, text: 'Overview', id: 'overview-2' },
      { level: 3, text: 'Overview', id: 'overview-3' },
    ]);
  });
});

describe('knowledge point extraction from headings', () => {
  it('prefers H2-H4 over the note title and cleans numbering and markup', () => {
    const content = [
      '# 操作系统复习',
      '## 1. 进程与线程',
      '### 1.1 **调度算法**',
      '## 二、内存管理',
      '## 目录',
      '## 进程与线程',
    ].join('\n');

    expect(extractHeadingTopics(content)).toEqual(['进程与线程', '调度算法', '内存管理']);
  });

  it('falls back to headings when the note only has H1 headings', () => {
    const content = ['# 进程管理', '# 内存管理'].join('\n');

    expect(extractHeadingTopics(content)).toEqual(['进程管理', '内存管理']);
  });

  it('returns an empty list when the note has no headings', () => {
    expect(extractHeadingTopics('just some plain text')).toEqual([]);
  });
});

describe('external links', () => {
  it('opens http links with noopener and leaves anchors alone', () => {
    const html = renderQuizMarkdown('[site](https://example.com)');
    expect(html).toContain('target="_blank"');
    expect(html).toContain('rel="noopener noreferrer"');

    expect(renderQuizMarkdown('[top](#top)')).not.toContain('target="_blank"');
  });
});
