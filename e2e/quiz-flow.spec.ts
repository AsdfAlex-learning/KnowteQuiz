import { expect, test } from '@playwright/test';
import { openNote, seedSettings } from './support/app';

test.beforeEach(async ({ request }) => {
  await seedSettings(request);
});

test('generates a quiz, grades answers and shows the result', async ({ page }) => {
  await page.goto('/');
  await openNote(page, 'concepts', 'rust-ownership');

  await page.getByTestId('generate-quiz').click();

  // Both stub questions are single-choice with A correct; pick B to answer wrong.
  await expect(page.getByTestId('question-text')).toContainText('What does ownership guarantee');
  await page.getByTestId('option-1').click();
  await page.getByTestId('submit-answer').click();
  await page.getByTestId('next-question').click();

  await expect(page.getByTestId('question-text')).toContainText('How many mutable references');
  await page.getByTestId('option-1').click();
  await page.getByTestId('submit-answer').click();
  await page.getByTestId('next-question').click();

  await expect(page.getByTestId('quiz-result')).toBeVisible();
  await expect(page.getByTestId('quiz-score')).toHaveText('0 / 2');
  await expect(page.getByTestId('quiz-result')).toContainText('What does ownership guarantee');
});
