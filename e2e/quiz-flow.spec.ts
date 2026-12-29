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

test('allows topic scope, reasoning, revisiting questions and manual mistake saving', async ({ page, request }) => {
  await page.goto('/');
  await openNote(page, 'concepts', 'rust-ownership');

  // Local heading parsing is shown for confirmation; then AI extraction can
  // replace the candidates with note-derived knowledge points.
  await expect(page.getByTestId('topics-status')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Move Semantics' })).toBeVisible();
  await page.getByTestId('topic-instruction').fill('按考点识别');
  await page.getByTestId('ai-extract-topics').click();
  await expect(page.getByTestId('topic-Ownership')).toBeVisible();
  await page.getByTestId('topic-Borrowing').click();
  await page.getByTestId('generate-quiz').click();

  await expect(page.getByTestId('question-text')).toContainText('What does ownership guarantee');
  await page.getByTestId('option-0').click();
  await page.getByTestId('submit-answer').click();

  // Basic mode still gives room to explain the choice, then hand it to AI.
  await expect(page.getByTestId('diagnose-reasoning')).toBeDisabled();
  await page.locator('textarea').fill('I chose A because ownership frees values deterministically.');
  await expect(page.getByTestId('diagnose-reasoning')).toBeEnabled();

  // Saving works for a correctly answered question too.
  await page.getByTestId('save-mistake-current').click();
  await expect(page.getByTestId('save-mistake-current')).toBeDisabled();
  await expect
    .poll(async () => {
      const response = await request.get('/api/mistakes');
      const entries = await response.json();
      return entries.some(
        (entry: { question: string; user_answer: string }) =>
          entry.question.includes('What does ownership guarantee') && entry.user_answer === 'A'
      );
    })
    .toBe(true);

  // Answer the second question, then navigate back to the first one.
  await page.getByTestId('next-question').click();
  await expect(page.getByTestId('question-text')).toContainText('How many mutable references');
  await page.getByTestId('option-1').click();
  await page.getByTestId('submit-answer').click();
  await page.getByTestId('question-nav-1').click();
  await expect(page.getByTestId('question-text')).toContainText('What does ownership guarantee');
  await expect(page.getByTestId('explanation')).toBeVisible();
});
