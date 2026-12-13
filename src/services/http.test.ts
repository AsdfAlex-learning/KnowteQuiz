import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { apiCall, jsonPost, parseJsonResponse, throwHttpError } from './http';

const tauri = vi.hoisted(() => ({
  isTauri: vi.fn(() => false),
  invoke: vi.fn(),
}));

vi.mock('./tauri', () => tauri);

function okResponse(body: string, status = 200): Response {
  return { ok: true, status, text: async () => body } as unknown as Response;
}

function errorResponse(body: string, status = 500): Response {
  return { ok: false, status, text: async () => body } as unknown as Response;
}

describe('apiCall', () => {
  let fetchMock: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    fetchMock = vi.fn(async () => okResponse('{"ok":true}'));
    vi.stubGlobal('fetch', fetchMock);
    tauri.isTauri.mockReturnValue(false);
    tauri.invoke.mockReset();
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('fetches the path without init and parses the JSON body in web mode', async () => {
    await expect(apiCall({ command: 'note_read', path: '/api/notes' })).resolves.toEqual({ ok: true });
    expect(fetchMock).toHaveBeenCalledWith('/api/notes');
  });

  it('passes init through and uses a custom parser when given', async () => {
    const parse = vi.fn(async () => 'parsed');

    await expect(apiCall({ command: 'note_read', path: '/api/notes', init: jsonPost({ a: 1 }), parse })).resolves.toBe(
      'parsed'
    );
    expect(fetchMock).toHaveBeenCalledWith('/api/notes', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: '{"a":1}',
    });
  });

  it('invokes the command without args in Tauri mode', async () => {
    tauri.isTauri.mockReturnValue(true);
    tauri.invoke.mockResolvedValue('from-tauri');

    await expect(apiCall({ command: 'note_read', path: '/api/notes' })).resolves.toBe('from-tauri');
    expect(tauri.invoke).toHaveBeenCalledWith('note_read');
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('invokes the command with args in Tauri mode', async () => {
    tauri.isTauri.mockReturnValue(true);
    tauri.invoke.mockResolvedValue('from-tauri');

    await apiCall({ command: 'note_read', args: { path: '/n.md' }, path: '/api/notes' });

    expect(tauri.invoke).toHaveBeenCalledWith('note_read', { path: '/n.md' });
  });

  it('throws the server message for a failed web response', async () => {
    fetchMock.mockResolvedValue(errorResponse('{"message":"note not found"}', 404));

    await expect(apiCall({ command: 'note_read', path: '/api/notes' })).rejects.toThrow('note not found');
  });
});

describe('throwHttpError', () => {
  it('prefers the message field of a JSON error body', async () => {
    await expect(throwHttpError(errorResponse('{"message":"boom"}'))).rejects.toThrow('boom');
  });

  it('falls back to the raw body when it is not JSON', async () => {
    await expect(throwHttpError(errorResponse('Failed to write mistakes.jsonl'))).rejects.toThrow(
      'HTTP 500: Failed to write mistakes.jsonl'
    );
  });

  it('falls back to the raw body when the JSON has no message', async () => {
    await expect(throwHttpError(errorResponse('{"error":"boom"}'))).rejects.toThrow('HTTP 500: {"error":"boom"}');
  });

  it('reports only the status for an empty body', async () => {
    await expect(throwHttpError(errorResponse(''))).rejects.toThrow('HTTP 500');
  });
});

describe('parseJsonResponse', () => {
  it('returns the parsed body', async () => {
    await expect(parseJsonResponse(okResponse('{"id":"m1"}'))).resolves.toEqual({ id: 'm1' });
  });

  it('throws the response text when it is not JSON', async () => {
    await expect(parseJsonResponse(okResponse('not json'))).rejects.toThrow('not json');
  });

  it('names the status when the body is empty', async () => {
    await expect(parseJsonResponse(okResponse('', 502))).rejects.toThrow('HTTP 502: Response is not valid JSON');
  });
});
