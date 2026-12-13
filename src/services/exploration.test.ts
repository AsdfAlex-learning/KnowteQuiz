import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  askExploration,
  askExplorationAside,
  confirmExplorationDomains,
  continueExploration,
  createExplorationSession,
  deleteExplorationSession,
  exportExplorationSession,
  finishExploration,
  getExplorationSession,
  importExplorationHistory,
  listExplorationSessions,
  nextExplorationQuestion,
  redoExploration,
  saveExplorationToVault,
  skipExploration,
  startExplorationStream,
  undoExploration,
  type ExplorationStreamHandlers,
} from './exploration';
import type { Domain, ExplorationStreamEvent, KnowledgeGraph } from '../types/exploration';

const tauri = vi.hoisted(() => ({
  isTauri: vi.fn(() => false),
  invoke: vi.fn(),
  runEventStream: vi.fn(),
}));

vi.mock('./tauri', () => tauri);

const domain: Domain = { id: 'd1', title: 'Ownership', concept_ids: ['c1'] };
const graph: KnowledgeGraph = { concepts: [], domains: [domain], root_order: [], domains_confirmed: true };

describe('exploration service', () => {
  let fetchMock: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    fetchMock = vi.fn(async () => ({ ok: true, status: 200, text: async () => '{"id":"s1"}' }));
    vi.stubGlobal('fetch', fetchMock);
    tauri.runEventStream.mockReset();
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  function lastCall(): [string, RequestInit | undefined] {
    const calls = fetchMock.mock.calls;
    const call = calls[calls.length - 1];
    return [call[0] as string, call[1] as RequestInit | undefined];
  }

  it('creates a session by posting the request body', async () => {
    await createExplorationSession({ source_paths: ['/n.md'], baseline: 40 });

    const [path, init] = lastCall();
    expect(path).toBe('/api/exploration/sessions');
    expect(init).toEqual({
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ source_paths: ['/n.md'], baseline: 40 }),
    });
  });

  it('lists sessions with a plain GET', async () => {
    await listExplorationSessions();

    const [path, init] = lastCall();
    expect(path).toBe('/api/exploration/sessions');
    expect(init).toBeUndefined();
  });

  it('encodes the session id in the path', async () => {
    await getExplorationSession('a b/c');

    expect(lastCall()[0]).toBe('/api/exploration/sessions/a%20b%2Fc');
  });

  it('deletes a session with DELETE', async () => {
    await deleteExplorationSession('s1');

    const [path, init] = lastCall();
    expect(path).toBe('/api/exploration/sessions/s1');
    expect(init).toEqual({ method: 'DELETE' });
  });

  it('asks for the next question with an empty POST', async () => {
    await nextExplorationQuestion('s1');

    const [path, init] = lastCall();
    expect(path).toBe('/api/exploration/sessions/s1/question');
    expect(init).toEqual({ method: 'POST' });
  });

  it('posts the answer as JSON', async () => {
    await askExploration('s1', 'my answer');

    const [path, init] = lastCall();
    expect(path).toBe('/api/exploration/sessions/s1/ask');
    expect(init?.body).toBe(JSON.stringify({ answer: 'my answer' }));
  });

  it('posts bodyless session actions', async () => {
    for (const [action, run] of [
      ['undo', undoExploration],
      ['redo', redoExploration],
      ['finish', finishExploration],
      ['skip', skipExploration],
    ] as const) {
      await run('s1');

      const [path, init] = lastCall();
      expect(path).toBe(`/api/exploration/sessions/s1/${action}`);
      expect(init).toEqual({ method: 'POST' });
    }
  });

  it('posts the aside question as JSON', async () => {
    await askExplorationAside('s1', 'why?');

    const [path, init] = lastCall();
    expect(path).toBe('/api/exploration/sessions/s1/btw');
    expect(init?.body).toBe(JSON.stringify({ question: 'why?' }));
  });

  it('exports, saves and continues a session', async () => {
    await exportExplorationSession('s1');
    expect(lastCall()).toEqual(['/api/exploration/sessions/s1/export', { method: 'POST' }]);

    await saveExplorationToVault('s1', 'notes.md');
    expect(lastCall()[0]).toBe('/api/exploration/sessions/s1/save');
    expect(lastCall()[1]?.body).toBe(JSON.stringify({ file_name: 'notes.md' }));

    await continueExploration('s1');
    expect(lastCall()).toEqual(['/api/exploration/sessions/s1/continue', { method: 'POST' }]);
  });

  it('imports history by posting the markdown', async () => {
    await importExplorationHistory({ markdown: '# session' });

    const [path, init] = lastCall();
    expect(path).toBe('/api/exploration/import');
    expect(init?.body).toBe(JSON.stringify({ markdown: '# session' }));
  });
});

describe('exploration streams', () => {
  beforeEach(() => {
    tauri.runEventStream.mockReset();
    tauri.runEventStream.mockResolvedValue(undefined);
  });

  function lastStreamSpec(): {
    command: string;
    path: string;
    body: unknown;
    signal?: AbortSignal;
    dispatch: (msg: ExplorationStreamEvent) => void;
  } {
    const calls = tauri.runEventStream.mock.calls;
    return calls[calls.length - 1][0];
  }

  function captureDispatch(): (msg: ExplorationStreamEvent) => void {
    return lastStreamSpec().dispatch;
  }

  it('starts a stream on the start endpoint', async () => {
    await startExplorationStream('s1', {});

    const spec = lastStreamSpec();
    expect(spec.command).toBe('exploration_start_stream');
    expect(spec.path).toBe('/api/exploration/sessions/s1/start');
    expect(spec.body).toEqual({});
  });

  it('confirms domains by streaming the chosen domains', async () => {
    const signal = new AbortController().signal;
    await confirmExplorationDomains('s1', { domains: [domain] }, {}, { signal });

    const spec = lastStreamSpec();
    expect(spec.command).toBe('exploration_confirm_domains');
    expect(spec.path).toBe('/api/exploration/sessions/s1/domains');
    expect(spec.body).toEqual({ domains: [domain] });
    expect(spec.signal).toBe(signal);
  });

  it('routes every stream event to its handler', async () => {
    const handlers: Required<ExplorationStreamHandlers> = {
      onPhase: vi.fn(),
      onDomainWarning: vi.fn(),
      onGraphReady: vi.fn(),
      onError: vi.fn(),
      onDone: vi.fn(),
    };

    await startExplorationStream('s1', handlers);
    const dispatch = captureDispatch();

    dispatch({ event: 'phase', data: { phase: 'mapping' } });
    dispatch({ event: 'domain_warning', data: { domains: [domain], warning: 'too broad' } });
    dispatch({ event: 'graph_ready', data: { graph } });
    dispatch({ event: 'error', data: { message: 'boom' } });
    dispatch({ event: 'done', data: { session_id: 's1' } });

    expect(handlers.onPhase).toHaveBeenCalledWith('mapping');
    expect(handlers.onDomainWarning).toHaveBeenCalledWith([domain], 'too broad');
    expect(handlers.onGraphReady).toHaveBeenCalledWith(graph);
    expect(handlers.onError).toHaveBeenCalledWith('boom');
    expect(handlers.onDone).toHaveBeenCalledWith('s1');
  });

  it('ignores events whose handler is not provided', async () => {
    await startExplorationStream('s1', {});
    const dispatch = captureDispatch();

    expect(() => {
      dispatch({ event: 'phase', data: { phase: 'mapping' } });
      dispatch({ event: 'done', data: { session_id: 's1' } });
    }).not.toThrow();
  });
});
