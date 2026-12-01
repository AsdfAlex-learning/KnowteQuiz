import { expect, test } from '@playwright/test';
import { openNote, seedSettings } from './support/app';

test.beforeEach(async ({ request }) => {
  await seedSettings(request);
});

test('opens a fixture note and renders its markdown', async ({ page }) => {
  await page.goto('/');
  await openNote(page, 'concepts', 'rust-ownership');

  const article = page.getByTestId('note-content');
  await expect(article.getByRole('heading', { level: 1, name: 'Rust Ownership' })).toBeVisible();
  await expect(article).toContainText('memory safety without a garbage collector');
  await expect(article.locator('code').first()).toContainText('String::from');
});
