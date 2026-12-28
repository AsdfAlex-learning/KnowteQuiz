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
 *
 * A page from a previous spec can fire whole-settings writes around its
 * teardown, and those writes may land during the next spec's seeding (they
 * carry that page's in-memory mode and expanded folders). The seed is
 * therefore not just written once but verified across a settle window: any
 * late write that drifts the file is detected and overwritten again.
 */
export async function seedSettings(request: APIRequestContext): Promise<void> {
  // Pages from previous specs can have whole-settings writes in flight when
  // Playwright closes them (scroll flush, layout persist); those land here.
  // Keep re-seeding until the file has stayed clean for a full second.
  const deadline = Date.now() + 4000;
  let cleanSince = 0;
  while (Date.now() < deadline) {
    const current = await request.get('/api/settings');
    expect(current.ok()).toBeTruthy();
    const settings = await current.json();

    settings.workspace.root_path = FIXTURE_NOTES;
    settings.workspace.selected_path = null;
    settings.workspace.expanded_dirs = [];
    settings.ui.layout.left_visible = true;
    settings.ui.layout.right_visible = true;
    // The layout persists the last workspace mode; specs must all start in the
    // reader even when a previous spec switched to exploration.
    settings.ui.last_mode = 'reader';
    settings.llm.base_url = STUB_LLM_URL;
    settings.llm.model = 'stub-model';
    settings.llm.provider = settings.llm.provider || 'custom';
    settings.llm.api_key = 'e2e-stub-key';

    const saved = await request.post('/api/settings', { data: settings });
    expect(saved.ok()).toBeTruthy();

    const check = await request.get('/api/settings');
    expect(check.ok()).toBeTruthy();
    const seeded = await check.json();
    const clean =
      seeded.ui?.last_mode === 'reader' &&
      seeded.workspace?.root_path === FIXTURE_NOTES &&
      Array.isArray(seeded.workspace?.expanded_dirs) &&
      seeded.workspace.expanded_dirs.length === 0;
    if (clean) {
      if (cleanSince === 0) cleanSince = Date.now();
      if (Date.now() - cleanSince >= 1000) return;
    } else {
      cleanSince = 0;
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error('seedSettings could not stabilise the settings file');
}

/** Open a note from the explorer tree by its display name (without `.md`). */
export async function openNote(page: Page, folder: string, note: string): Promise<void> {
  const tree = page.getByTestId('file-tree');
  const folderItem = tree.getByTestId('folder-item').filter({ hasText: folder });
  // Idempotent: a previous spec may have left the folder expanded (expanded
  // dirs persist in settings), and clicking an expanded folder collapses it.
  if ((await folderItem.getAttribute('aria-expanded')) !== 'true') {
    await folderItem.click();
  }
  await tree.getByTestId('note-item').filter({ hasText: note }).click();
  await expect(page.getByTestId('note-content')).toBeVisible();
}
