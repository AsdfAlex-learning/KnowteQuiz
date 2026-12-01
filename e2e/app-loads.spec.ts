import { expect, test } from '@playwright/test';
import { seedSettings } from './support/app';

test.beforeEach(async ({ request }) => {
  await seedSettings(request);
});

test('renders the three-panel shell', async ({ page }) => {
  await page.goto('/');

  await expect(page.getByTestId('app-shell')).toBeVisible();
  await expect(page.getByTestId('explorer-panel')).toBeVisible();
  await expect(page.getByTestId('reader-panel')).toBeVisible();
  await expect(page.getByTestId('right-panel')).toBeVisible();
  await expect(page.getByTestId('file-tree')).toBeVisible();
  await expect(page.getByTestId('reader-panel')).toContainText('KnowteQuiz');
});
