import path from 'node:path';
import { expect, type APIRequestContext, type Page } from '@playwright/test';

export const APP_URL = 'http://127.0.0.1:14201';
export const STUB_LLM_URL = 'http://127.0.0.1:14202/v1';
export const FIXTURE_NOTES = path.resolve(process.cwd(), 'fixture-notes');

/**
 * Persist the workspace root and the stub LLM endpoint before the app boots.
 *
 * The UI reads settings once on mount (`App.vue`), so every spec seeds via the
 * HTTP API first and only then navigates. The web server is started with
 * `--data-dir=/tmp/kq-e2e`, so this never touches real user data.
 */
export async function seedSettings(request: APIRequestContext): Promise<void> {
  const current = await request.get('/api/settings');
  expect(current.ok()).toBeTruthy();
  const settings = await current.json();

  settings.workspace.root_path = FIXTURE_NOTES;
  settings.workspace.selected_path = null;
  settings.workspace.expanded_dirs = [];
  settings.ui.layout.left_visible = true;
  settings.ui.layout.right_visible = true;
  settings.llm.base_url = STUB_LLM_URL;
  settings.llm.model = 'stub-model';
  settings.llm.provider = settings.llm.provider || 'custom';
  settings.llm.api_key = 'e2e-stub-key';

  const saved = await request.post('/api/settings', { data: settings });
  expect(saved.ok()).toBeTruthy();
}

/** Open a note from the explorer tree by its display name (without `.md`). */
export async function openNote(page: Page, folder: string, note: string): Promise<void> {
  const tree = page.getByTestId('file-tree');
  await tree.getByTestId('folder-item').filter({ hasText: folder }).click();
  await tree.getByTestId('note-item').filter({ hasText: note }).click();
  await expect(page.getByTestId('note-content')).toBeVisible();
}
