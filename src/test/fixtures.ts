import type { QuizQuestion } from '@/types/quiz';

export function makeQuestion(overrides: Partial<QuizQuestion> = {}): QuizQuestion {
  return {
    id: 'q1',
    question_type: 'single',
    question: 'Pick one.',
    options: ['A. Alpha', 'B. Beta'],
    answer: 'A',
    explanation: '',
    ...overrides,
  };
}
