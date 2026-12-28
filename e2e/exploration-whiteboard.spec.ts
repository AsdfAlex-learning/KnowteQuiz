import { expect, test } from '@playwright/test';
import { seedSettings } from './support/app';

test.beforeEach(async ({ request }) => {
  await seedSettings(request);
});

/**
 * Drives a full exploration turn against the route-aware stub LLM and asserts
 * the interactive whiteboard end to end: the stub's turn response carries a
 * function-plot viz block, the frontend must render the widget, and moving the
 * parameter slider must visibly change the plotted curve.
 */
test('renders an interactive function plot on the whiteboard and reacts to the slider', async ({ page, request }) => {
  await page.goto('/');

  // Switch to exploration mode and select one note as the source.
  await page.getByTestId('mode-toggle').click();
  const tree = page.getByTestId('file-tree');
  await tree.getByTestId('folder-item').filter({ hasText: 'concepts' }).click();
  await tree.getByTestId('note-item').filter({ hasText: 'rust-ownership' }).click();

  // Start the session; the stub returns a single-domain graph, so no domain
  // confirmation step appears.
  await page.getByTestId('start-exploration').click();
  await expect(page.getByTestId('exploration-question')).toContainText('What does ownership guarantee in Rust?');

  // The whiteboard is empty until the first answer produces one.
  await expect(page.getByTestId('viz-function-plot')).toHaveCount(0);

  // Answer the question; the stub's turn response advances to the next concept
  // and attaches a whiteboard with markdown + function plot.
  await page.getByTestId('exploration-input').fill('Each value has a single owner.');
  await page.getByTestId('exploration-send').click();

  await expect(page.getByTestId('viz-function-plot')).toBeVisible();
  await expect(page.getByTestId('viz-curve')).toBeVisible();
  await expect(page.getByTestId('exploration-question')).toContainText('How does borrowing relate to ownership?');

  // Moving the amplitude slider must change the plotted curve (the y scale is
  // fixed per spec, so the change is visible rather than normalised away).
  const curve = page.getByTestId('viz-curve');
  const before = await curve.getAttribute('points');
  const slider = page.getByTestId('viz-slider-A');
  await slider.focus();
  for (let i = 0; i < 5; i++) {
    await page.keyboard.press('ArrowRight');
  }
  const after = await curve.getAttribute('points');
  expect(after).not.toBe(before);

  // Finishing the second concept completes the session.
  await page.getByTestId('exploration-input').fill('Borrowing references values without owning them.');
  await page.getByTestId('exploration-send').click();
  await expect(page.getByTestId('exploration-turn').last()).toContainText('Borrowing');

  // Switch back to reader mode and wait until that is persisted: settings
  // writes trailing this page's teardown then cannot pollute the next spec.
  await page.getByTestId('mode-toggle').click();
  await expect(page.getByTestId('start-exploration')).toHaveCount(0);
  await expect
    .poll(async () => (await (await request.get('/api/settings')).json()).ui.last_mode, { timeout: 3000 })
    .toBe('reader');
});
