import type {
  ConnectionTestResult,
  DataBackupResult,
  DataRestoreResult,
  DataStatus,
  LlmConfig,
  Settings,
} from '../types/settings';
import { invoke, isTauri } from './tauri';
import { apiCall, jsonPost, parseJsonResponse, throwHttpError } from './http';
import { webMediaUrlForName } from '../utils/media';
import { translate } from '../utils/i18n';

export function getSettings(): Promise<Settings> {
  return apiCall({ command: 'get_settings', path: '/api/settings' });
}

export function saveSettings(settings: Settings): Promise<boolean> {
  return apiCall({ command: 'save_settings', args: { settings }, path: '/api/settings', init: jsonPost(settings) });
}

export function testConnection(llm?: LlmConfig): Promise<ConnectionTestResult> {
  // A provided llm probes an edited-but-unsaved config; omitting it probes
  // the saved settings (both runtimes treat a null field the same way).
  return apiCall({
    command: 'test_connection',
    args: { llm: llm ?? null },
    path: '/api/test-connection',
    init: jsonPost({ llm: llm ?? null }),
  });
}

export function backupData(): Promise<DataBackupResult> {
  return apiCall({ command: 'backup_data', path: '/api/data/backup', init: { method: 'POST' } });
}

export function getDataStatus(): Promise<DataStatus> {
  return apiCall({ command: 'get_data_status', path: '/api/data/status' });
}

export function restoreLatestBackup(): Promise<DataRestoreResult> {
  return apiCall({ command: 'restore_latest_backup', path: '/api/data/restore-latest', init: { method: 'POST' } });
}

export async function openDataDir(): Promise<string> {
  if (isTauri()) {
    return invoke<string>('open_data_dir');
  }
  throw new Error(
    translate('settings_page.data_dir_desktop_only', 'Opening the data directory is only supported in the desktop app')
  );
}

export interface MediaSaved {
  name: string;
  path: string;
  size_bytes: number;
}

export type MediaKind = 'image' | 'video';

export async function saveMediaFile(file: File, kind: MediaKind): Promise<MediaSaved> {
  const dot = file.name.lastIndexOf('.');
  const extension = dot >= 0 ? file.name.slice(dot + 1) : '';
  return saveMediaBytes(new Uint8Array(await file.arrayBuffer()), extension, kind);
}

export async function saveMediaBytes(bytes: Uint8Array, extension: string, kind: MediaKind): Promise<MediaSaved> {
  const file_name = `media.${extension}`;
  if (isTauri()) {
    // Raw IPC body: avoids base64-encoding a 50 MB video into the JSON bridge.
    return invoke<MediaSaved>('save_media_file', bytes, {
      headers: { 'x-kq-kind': kind, 'x-kq-file-name': file_name },
    });
  }
  const params = new URLSearchParams({ kind, file_name });
  // The byte view always spans its whole buffer here, so posting the buffer
  // is equivalent to posting the view (and satisfies BodyInit typings).
  const res = await fetch(`/api/data/media?${params}`, {
    method: 'POST',
    body: bytes.buffer as ArrayBuffer,
  });
  if (!res.ok) await throwHttpError(res);
  const saved = await parseJsonResponse<MediaSaved>(res);
  return { ...saved, path: webMediaUrlForName(saved.name) };
}

export interface LlmCapabilities {
  available_models: string[];
  supports_streaming: boolean;
  supports_response_format: boolean;
  default_model: string;
}

export function probeLlm(): Promise<LlmCapabilities> {
  return apiCall({ command: 'probe_llm', path: '/api/probe-llm', init: { method: 'POST' } });
}

export function listLlmModels(llm?: LlmConfig): Promise<string[]> {
  return apiCall({
    command: 'list_models',
    args: { llm: llm ?? null },
    path: '/api/llm/models',
    init: jsonPost({ llm: llm ?? null }),
  });
}
