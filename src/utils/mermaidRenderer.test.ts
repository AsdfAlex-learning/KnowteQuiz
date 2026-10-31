import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import MarkdownIt from 'markdown-it';

const mermaidMock = vi.hoisted(() => ({
  initialize: vi.fn(),
  render: vi.fn(),
}));

vi.mock('mermaid', () => ({ default: mermaidMock }));

async function loadMermaidModule() {
  return import('./mermaidRenderer');
}

function createMermaidBlock(source: string): { host: HTMLElement; block: HTMLElement } {
  const block = document.createElement('div');
  block.setAttribute('data-mermaid-block', '');

  const template = document.createElement('template');
  template.setAttribute('data-mermaid-source', '');
  template.content.textContent = source;

  const output = document.createElement('div');
  output.setAttribute('data-mermaid-output', '');

  const fallback = document.createElement('div');
  fallback.setAttribute('data-mermaid-fallback', '');
  fallback.hidden = true;

  block.append(template, output, fallback);
  const host = document.createElement('div');
  host.appendChild(block);
  document.body.appendChild(host);
  return { host, block };
}

describe('mermaid fence', () => {
  it('turns a mermaid fence into an inert placeholder with escaped source', async () => {
    const { installMermaidFence } = await loadMermaidModule();
    const md = new MarkdownIt({ html: false });
    installMermaidFence(md);

    const html = md.render('```mermaid\ngraph TD; A[<script>alert(1)</script>] --> B\n```');

    expect(html).toContain('data-mermaid-block');
    expect(html).toContain('data-mermaid-source');
    expect(html).not.toContain('<script>');
    expect(html).toContain('&lt;script&gt;');

    const container = document.createElement('div');
    container.innerHTML = html;
    const source = container.querySelector<HTMLTemplateElement>('template[data-mermaid-source]');
    expect(source?.content.textContent).toContain('graph TD');
    expect(source?.content.textContent).toContain('<script>');
  });

  it('keeps non-mermaid fences on the default renderer', async () => {
    const { installMermaidFence } = await loadMermaidModule();
    const md = new MarkdownIt({ html: false });
    installMermaidFence(md);

    const html = md.render('```js\nconst value = 1;\n```');

    expect(html).not.toContain('data-mermaid-block');
    expect(html).toContain('<pre><code class="language-js">');
    expect(html).toContain('const value = 1;');
  });

  it('accepts mixed-case mermaid info strings', async () => {
    const { installMermaidFence } = await loadMermaidModule();
    const md = new MarkdownIt({ html: false });
    installMermaidFence(md);

    expect(md.render('```Mermaid\ngraph TD; A-->B\n```')).toContain('data-mermaid-block');
  });
});

describe('mermaid rendering', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
    document.documentElement.style.colorScheme = '';
    mermaidMock.initialize.mockReset();
    mermaidMock.render.mockReset();
  });

  afterEach(() => {
    document.documentElement.style.colorScheme = '';
  });

  it('renders SVG with strict security and the dark theme', async () => {
    mermaidMock.render.mockResolvedValue({ svg: '<svg data-testid="diagram"></svg>' });
    const { renderMermaidIn } = await loadMermaidModule();
    const { host, block } = createMermaidBlock('graph TD; A-->B');

    await renderMermaidIn(host);

    expect(mermaidMock.initialize).toHaveBeenCalledWith(
      expect.objectContaining({
        startOnLoad: false,
        securityLevel: 'strict',
        suppressErrorRendering: true,
        theme: 'dark',
      })
    );
    expect(mermaidMock.render).toHaveBeenCalledWith(expect.stringMatching(/^mermaid-\d+$/), 'graph TD; A-->B');
    expect(block.querySelector('[data-mermaid-output]')?.innerHTML).toContain('<svg');
    expect(block.dataset.mermaidState).toBe('rendered');
  });

  it('uses the default theme when the document is light', async () => {
    document.documentElement.style.colorScheme = 'light';
    mermaidMock.render.mockResolvedValue({ svg: '<svg></svg>' });
    const { renderMermaidIn } = await loadMermaidModule();
    const { host } = createMermaidBlock('graph TD; A-->B');

    await renderMermaidIn(host);

    expect(mermaidMock.initialize).toHaveBeenCalledWith(expect.objectContaining({ theme: 'default' }));
  });

  it('does not re-render unchanged source and theme', async () => {
    mermaidMock.render.mockResolvedValue({ svg: '<svg></svg>' });
    const { renderMermaidIn } = await loadMermaidModule();
    const { host } = createMermaidBlock('graph TD; A-->B');

    await renderMermaidIn(host);
    await renderMermaidIn(host);

    expect(mermaidMock.render).toHaveBeenCalledTimes(1);
  });

  it('re-renders when forced after a theme change', async () => {
    mermaidMock.render.mockResolvedValue({ svg: '<svg></svg>' });
    const { renderMermaidIn } = await loadMermaidModule();
    const { host } = createMermaidBlock('graph TD; A-->B');

    await renderMermaidIn(host);
    document.documentElement.style.colorScheme = 'light';
    await renderMermaidIn(host, { force: true });

    expect(mermaidMock.render).toHaveBeenCalledTimes(2);
    expect(mermaidMock.initialize).toHaveBeenLastCalledWith(expect.objectContaining({ theme: 'default' }));
  });

  it('shows the source and an error message when rendering fails', async () => {
    mermaidMock.render.mockRejectedValue(new Error('syntax error'));
    const { renderMermaidIn } = await loadMermaidModule();
    const { host, block } = createMermaidBlock('graph TD; A-->');

    await renderMermaidIn(host);

    const fallback = block.querySelector<HTMLElement>('[data-mermaid-fallback]');
    expect(block.dataset.mermaidState).toBe('error');
    expect(block.querySelector('[data-mermaid-output]')?.childNodes).toHaveLength(0);
    expect(fallback?.hidden).toBe(false);
    expect(fallback?.textContent).toContain('failed to render');
    expect(fallback?.textContent).toContain('graph TD; A-->');
    expect(fallback?.querySelector('script')).toBeNull();
  });

  it('renders every block in the root', async () => {
    mermaidMock.render.mockResolvedValue({ svg: '<svg></svg>' });
    const { renderMermaidIn } = await loadMermaidModule();
    const first = createMermaidBlock('graph TD; A-->B');
    const second = createMermaidBlock('graph TD; B-->C');

    await renderMermaidIn(document);

    expect(mermaidMock.render).toHaveBeenCalledTimes(2);
    expect(first.block.dataset.mermaidState).toBe('rendered');
    expect(second.block.dataset.mermaidState).toBe('rendered');
  });
});
