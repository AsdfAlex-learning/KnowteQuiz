import type { LlmRunKind, LlmRunRecord, LlmRunSummary } from '../types/llmRun';
import { apiCall } from './http';

export interface LlmRunListFilter {
  limit?: number;
  kind?: LlmRunKind;
}

/**
 * List recorded LLM runs, newest first. Metadata only — the prompt and raw
 * response are fetched per-run via `getRunContent`.
 */
export function listLlmRuns(filter?: LlmRunListFilter): Promise<LlmRunSummary[]> {
  return apiCall({
    command: 'llm_list_runs',
    args: { limit: filter?.limit ?? null, kind: filter?.kind ?? null },
    path: `/api/llm/runs${runListQuery(filter)}`,
  });
}

function runListQuery(filter?: LlmRunListFilter): string {
  const params = new URLSearchParams();
  if (filter?.limit !== undefined) params.set('limit', String(filter.limit));
  if (filter?.kind) params.set('kind', filter.kind);
  const query = params.toString();
  return query ? `?${query}` : '';
}

/** Full record for a single run (still no prompt/response bodies). */
export function getLlmRun(id: string): Promise<LlmRunRecord> {
  return apiCall({ command: 'llm_get_run', args: { id }, path: `/api/llm/runs/${encodeURIComponent(id)}` });
}

/**
 * Read the recorded prompt or raw response of a run as plain text. Returns an
 * empty string when that content was not recorded (e.g. `record_llm_io` off).
 */
export function getRunContent(id: string, field: 'prompt' | 'response'): Promise<string> {
  return apiCall({
    command: 'llm_get_run_content',
    args: { id, field },
    path: `/api/llm/runs/${encodeURIComponent(id)}/${field}`,
    parse: (res) => res.text(),
  });
}
