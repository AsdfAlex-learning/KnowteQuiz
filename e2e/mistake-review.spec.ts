import { expect, test, type Page } from '@playwright/test';
import { openNote, seedSettings } from './support/app';

const QUESTION = 'What does ownership guarantee in Rust?';

async function reviewCount(page: Page): Promise<number> {
  const text = (await page.getByTestId('review-count').textContent()) ?? '';
  const match = text.match(/\d+/);
  expect(match, `review count text should contain a number, got "${text}"`).not.toBeNull();
  return Number(match![0]);
}

test.beforeEach(async ({ request }) => {
  await seedSettings(request);
});

test('saves a wrong answer, then a review rating bumps review_count', async ({ page }) => {
  await page.goto('/');
  await openNote(page, 'concepts', 'rust-ownership');

  await page.getByTestId('generate-quiz').click();
  await expect(page.getByTestId('question-text')).toContainText('What does ownership guarantee');

  // First question: answer wrong, submit, advance.
  await page.getByTestId('option-1').click();
  await page.getByTestId('submit-answer').click();
  await page.getByTestId('next-question').click();

  // Second question: answer and advance to the result screen.
  await expect(page.getByTestId('question-text')).toContainText('How many mutable references');
  await page.getByTestId('option-1').click();
  await page.getByTestId('submit-answer').click();
  await page.getByTestId('next-question').click();

  await expect(page.getByTestId('quiz-result')).toBeVisible();

  // Save the first wrong answer to the error book.
  const saveButton = page.getByTestId('save-mistake').first();
  await saveButton.click();
  await expect(page.getByTestId('quiz-result')).toContainText('已保存');

  await page.getByTestId('tab-mistakes').click();
  const item = page.getByTestId('mistake-item').filter({ hasText: QUESTION }).first();
  await expect(item).toBeVisible();
  await item.click();

  await expect(page.getByTestId('review-count')).toBeVisible();
  const before = await reviewCount(page);

  await page.getByTestId('rate-2').click();
  await expect.poll(() => reviewCount(page)).toBe(before + 1);
});
