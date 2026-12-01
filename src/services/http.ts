import { invoke, isTauri } from './tauri';

async function readErrorMessage(res: Response): Promise<string> {
  const body = await res.text();
  if (!body) return `HTTP ${res.status}`;
  try {
    const payload = JSON.parse(body) as { message?: unknown };
    if (typeof payload.message === 'string' && payload.message) return payload.message;
  } catch {
    // Plain-text error body; use it verbatim.
  }
  return `HTTP ${res.status}: ${body}`;
}

export async function throwHttpError(res: Response): Promise<never> {
  throw new Error(await readErrorMessage(res));
}

export async function parseJsonResponse<T>(res: Response): Promise<T> {
  const text = await res.text();
  try {
    return JSON.parse(text) as T;
  } catch {
    throw new Error(text || `HTTP ${res.status}: Response is not valid JSON`);
  }
}

export interface ApiCallOptions<T> {
  command: string;
  args?: Record<string, unknown>;
  path: string;
  init?: RequestInit;
  parse?: (res: Response) => Promise<T>;
}

/**
 * Dual-runtime call: Tauri invoke or web fetch with the shared error/parse
 * funnel. Keeps every service function free of the isTauri branch boilerplate.
 */
export async function apiCall<T>({ command, args, path, init, parse }: ApiCallOptions<T>): Promise<T> {
  if (isTauri()) {
    return args === undefined ? invoke<T>(command) : invoke<T>(command, args);
  }
  const res = init === undefined ? await fetch(path) : await fetch(path, init);
  if (!res.ok) await throwHttpError(res);
  return (parse ?? parseJsonResponse<T>)(res);
}

export function jsonPost(data: unknown): RequestInit {
  return {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(data),
  };
}
