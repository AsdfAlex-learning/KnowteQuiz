import type { DirectoryListing, NoteTreeNode, NoteContent } from '../types/note';
import { invoke, isTauri } from './tauri';
import { apiCall } from './http';
import { openFolderPicker } from '../composables/useFolderPicker';

export async function selectFolder(): Promise<string | null> {
  if (isTauri()) {
    return invoke<string | null>('select_folder');
  }
  // Browsers cannot hand the backend an absolute path, so the web runtime uses
  // an in-app directory browser backed by the local server.
  return openFolderPicker();
}

export function listDirectories(path?: string): Promise<DirectoryListing> {
  const query = path ? `?path=${encodeURIComponent(path)}` : '';
  return apiCall({ command: 'list_directories', args: { path: path ?? null }, path: `/api/fs/dirs${query}` });
}

export function scanNotes(rootPath: string): Promise<NoteTreeNode[]> {
  const params = new URLSearchParams({ root_path: rootPath });
  return apiCall({ command: 'scan_notes', args: { rootPath }, path: `/api/notes/scan?${params}` });
}

export function readNote(path: string): Promise<NoteContent> {
  const params = new URLSearchParams({ path });
  return apiCall({ command: 'read_note', args: { path }, path: `/api/notes/read?${params}` });
}
