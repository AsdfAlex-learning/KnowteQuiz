import type {
  ConfirmExplorationDomainsRequest,
  CreateExplorationSessionRequest,
  Domain,
  ExplorationExportResult,
  ExplorationSession,
  ExplorationSessionSummary,
  ExplorationStreamEvent,
  ImportExplorationRequest,
  KnowledgeGraph,
} from '../types/exploration';
import { invoke, isTauri, webStream } from './tauri';
import { apiCall, jsonPost } from './http';

export interface StreamOptions {
  signal?: AbortSignal;
}

export interface ExplorationStreamHandlers {
  onPhase?: (phase: string) => void;
  onDomainWarning?: (domains: Domain[], warning: string) => void;
  onGraphReady?: (graph: KnowledgeGraph) => void;
  onError?: (message: string) => void;
  onDone?: (sessionId: string) => void;
}

function dispatchExplorationEvent(msg: ExplorationStreamEvent, handlers: ExplorationStreamHandlers): void {
  switch (msg.event) {
    case 'phase':
      handlers.onPhase?.(msg.data.phase);
      break;
    case 'domain_warning':
      handlers.onDomainWarning?.(msg.data.domains, msg.data.warning);
      break;
    case 'graph_ready':
      handlers.onGraphReady?.(msg.data.graph);
      break;
    case 'error':
      handlers.onError?.(msg.data.message);
      break;
    case 'done':
      handlers.onDone?.(msg.data.session_id);
      break;
  }
}

export function createExplorationSession(request: CreateExplorationSessionRequest): Promise<ExplorationSession> {
  return apiCall({
    command: 'exploration_create',
    args: { request },
    path: '/api/exploration/sessions',
    init: jsonPost(request),
  });
}

export function listExplorationSessions(): Promise<ExplorationSessionSummary[]> {
  return apiCall({ command: 'exploration_list', path: '/api/exploration/sessions' });
}

export function getExplorationSession(sessionId: string): Promise<ExplorationSession> {
  return apiCall({
    command: 'exploration_get',
    args: { sessionId },
    path: `/api/exploration/sessions/${encodeURIComponent(sessionId)}`,
  });
}

export function deleteExplorationSession(sessionId: string): Promise<boolean> {
  return apiCall({
    command: 'exploration_delete',
    args: { sessionId },
    path: `/api/exploration/sessions/${encodeURIComponent(sessionId)}`,
    init: { method: 'DELETE' },
  });
}

export async function startExplorationStream(
  sessionId: string,
  handlers: ExplorationStreamHandlers,
  options: StreamOptions = {}
): Promise<void> {
  const path = `/api/exploration/sessions/${encodeURIComponent(sessionId)}/start`;
  if (isTauri()) {
    const { Channel } = await import('@tauri-apps/api/core');
    const channel = new Channel<ExplorationStreamEvent>();
    channel.onmessage = (msg) => dispatchExplorationEvent(msg, handlers);
    await invoke('exploration_start_stream', { sessionId, onEvent: channel });
    return;
  }
  await webStream<ExplorationStreamEvent>(path, {}, (msg) => dispatchExplorationEvent(msg, handlers), options.signal);
}

export async function confirmExplorationDomains(
  sessionId: string,
  request: ConfirmExplorationDomainsRequest,
  handlers: ExplorationStreamHandlers,
  options: StreamOptions = {}
): Promise<void> {
  const path = `/api/exploration/sessions/${encodeURIComponent(sessionId)}/domains`;
  if (isTauri()) {
    const { Channel } = await import('@tauri-apps/api/core');
    const channel = new Channel<ExplorationStreamEvent>();
    channel.onmessage = (msg) => dispatchExplorationEvent(msg, handlers);
    await invoke('exploration_confirm_domains', {
      sessionId,
      request,
      onEvent: channel,
    });
    return;
  }
  await webStream<ExplorationStreamEvent>(
    path,
    request,
    (msg) => dispatchExplorationEvent(msg, handlers),
    options.signal
  );
}

export function nextExplorationQuestion(sessionId: string): Promise<ExplorationSession> {
  return apiCall({
    command: 'exploration_next_question',
    args: { sessionId },
    path: `/api/exploration/sessions/${encodeURIComponent(sessionId)}/question`,
    init: { method: 'POST' },
  });
}

export function askExploration(sessionId: string, answer: string): Promise<ExplorationSession> {
  return apiCall({
    command: 'exploration_ask',
    args: { sessionId, request: { answer } },
    path: `/api/exploration/sessions/${encodeURIComponent(sessionId)}/ask`,
    init: jsonPost({ answer }),
  });
}

function sessionAction<T>(command: string, sessionId: string, action: string, body?: unknown): Promise<T> {
  return apiCall<T>({
    command,
    args: body === undefined ? { sessionId } : { sessionId, request: body },
    path: `/api/exploration/sessions/${encodeURIComponent(sessionId)}/${action}`,
    init: body === undefined ? { method: 'POST' } : jsonPost(body),
  });
}

export function undoExploration(sessionId: string): Promise<ExplorationSession> {
  return sessionAction('exploration_undo', sessionId, 'undo');
}

export function redoExploration(sessionId: string): Promise<ExplorationSession> {
  return sessionAction('exploration_redo', sessionId, 'redo');
}

export function finishExploration(sessionId: string): Promise<ExplorationSession> {
  return sessionAction('exploration_finish', sessionId, 'finish');
}

export function skipExploration(sessionId: string): Promise<ExplorationSession> {
  return sessionAction('exploration_skip', sessionId, 'skip');
}

export function askExplorationAside(sessionId: string, question: string): Promise<ExplorationSession> {
  return sessionAction('exploration_aside', sessionId, 'btw', { question });
}

export function exportExplorationSession(sessionId: string): Promise<ExplorationExportResult> {
  return apiCall({
    command: 'exploration_export',
    args: { sessionId },
    path: `/api/exploration/sessions/${encodeURIComponent(sessionId)}/export`,
    init: { method: 'POST' },
  });
}

export function saveExplorationToVault(sessionId: string, fileName: string): Promise<string> {
  return apiCall({
    command: 'exploration_save_to_vault',
    args: { sessionId, fileName },
    path: `/api/exploration/sessions/${encodeURIComponent(sessionId)}/save`,
    init: jsonPost({ file_name: fileName }),
  });
}

export function importExplorationHistory(request: ImportExplorationRequest): Promise<ExplorationSession> {
  return apiCall({
    command: 'exploration_import',
    args: { request },
    path: '/api/exploration/import',
    init: jsonPost(request),
  });
}

export function continueExploration(sessionId: string): Promise<ExplorationSession> {
  return apiCall({
    command: 'exploration_continue',
    args: { sessionId },
    path: `/api/exploration/sessions/${encodeURIComponent(sessionId)}/continue`,
    init: { method: 'POST' },
  });
}
