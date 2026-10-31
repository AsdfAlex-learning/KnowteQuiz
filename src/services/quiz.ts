import type {
  QuizStreamParams,
  QuizQuestion,
  QuizEvent,
  DiagnosisEvent,
  DiagnosisReport,
  BlindSpot,
  DiagnosisRound,
} from '../types';
import { invoke, isTauri, webStream } from './tauri';
import { createLocalId } from '../utils/id';
import { apiCall } from './http';

export interface StreamOptions {
  signal?: AbortSignal;
}

interface QuizEventHandlers {
  onPhase: (phase: string) => void;
  onChunk: (q: QuizQuestion) => void;
  onDone: (total: number) => void;
  onError: (msg: string) => void;
}

function dispatchQuizEvent(msg: QuizEvent, h: QuizEventHandlers): void {
  if (msg.event === 'phase') h.onPhase(msg.data.phase);
  else if (msg.event === 'chunk') h.onChunk(msg.data);
  else if (msg.event === 'done') h.onDone(msg.data.total);
  else if (msg.event === 'error') h.onError(msg.data.message);
}

interface DiagnosisEventHandlers {
  onPhase?: (phase: string) => void;
  onInitial: (data: DiagnosisRound) => void;
  onFollowUp: (data: { question: string; blind_spots: BlindSpot[] }) => void;
  onReport: (data: DiagnosisReport) => void;
  onError: (msg: string) => void;
}

function dispatchDiagnosisEvent(msg: DiagnosisEvent, h: DiagnosisEventHandlers): void {
  if (msg.event === 'phase') h.onPhase?.(msg.data.phase);
  else if (msg.event === 'initial') h.onInitial(msg.data);
  else if (msg.event === 'follow_up') h.onFollowUp(msg.data);
  else if (msg.event === 'report') h.onReport(msg.data);
  else if (msg.event === 'error') h.onError(msg.data.message);
}

export async function generateQuiz(
  params: QuizStreamParams,
  onPhase: (phase: string) => void,
  onChunk: (q: QuizQuestion) => void,
  onDone: (total: number) => void,
  onError: (msg: string) => void,
  options: StreamOptions = {}
): Promise<void> {
  const handlers: QuizEventHandlers = { onPhase, onChunk, onDone, onError };
  if (isTauri()) {
    const { Channel } = await import('@tauri-apps/api/core');
    const channel = new Channel<QuizEvent>();
    channel.onmessage = (msg) => dispatchQuizEvent(msg, handlers);
    await invoke('generate_quiz', { params, onEvent: channel });
  } else {
    await webStream<QuizEvent>('/api/quiz/generate', params, (msg) => dispatchQuizEvent(msg, handlers), options.signal);
  }
}

export async function submitAnswerAdvanced(
  question: string,
  correct_answer: string,
  user_answer: string,
  user_reasoning: string,
  note_path: string,
  onPhase: ((phase: string) => void) | undefined,
  onInitial: (data: DiagnosisRound) => void,
  onFollowUp: (data: { question: string; blind_spots: BlindSpot[] }) => void,
  onReport: (data: DiagnosisReport) => void,
  onError: (msg: string) => void,
  options: StreamOptions = {}
): Promise<string> {
  const handlers: DiagnosisEventHandlers = { onPhase, onInitial, onFollowUp, onReport, onError };
  if (isTauri()) {
    const { Channel } = await import('@tauri-apps/api/core');
    const channel = new Channel<DiagnosisEvent>();
    channel.onmessage = (msg) => dispatchDiagnosisEvent(msg, handlers);
    return invoke<string>('submit_answer_advanced', {
      question,
      correctAnswer: correct_answer,
      userAnswer: user_answer,
      userReasoning: user_reasoning,
      notePath: note_path,
      onEvent: channel,
    });
  }
  const sessionId = createLocalId('web');
  await webStream<DiagnosisEvent>(
    '/api/quiz/diagnose',
    {
      session_id: sessionId,
      question,
      correct_answer,
      user_answer,
      user_reasoning,
      note_path,
    },
    (msg) => dispatchDiagnosisEvent(msg, handlers),
    options.signal
  );
  return sessionId;
}

export async function diagnoseFollowUp(
  sessionId: string,
  userReply: string,
  onPhase: ((phase: string) => void) | undefined,
  onFollowUp: (data: { question: string; blind_spots: BlindSpot[] }) => void,
  onReport: (data: DiagnosisReport) => void,
  onError: (msg: string) => void,
  options: StreamOptions = {}
): Promise<void> {
  const handlers: DiagnosisEventHandlers = { onPhase, onInitial: () => {}, onFollowUp, onReport, onError };
  if (isTauri()) {
    const { Channel } = await import('@tauri-apps/api/core');
    const channel = new Channel<DiagnosisEvent>();
    channel.onmessage = (msg) => dispatchDiagnosisEvent(msg, handlers);
    await invoke('diagnose_follow_up', { sessionId, userReply, onEvent: channel });
  } else {
    await webStream<DiagnosisEvent>(
      `/api/quiz/diagnose/${sessionId}/follow_up`,
      {
        user_reply: userReply,
      },
      (msg) => dispatchDiagnosisEvent(msg, handlers),
      options.signal
    );
  }
}

export function generateDiagnosisReport(sessionId: string): Promise<DiagnosisReport> {
  return apiCall({
    command: 'generate_diagnosis_report',
    args: { sessionId },
    path: `/api/quiz/diagnose/${encodeURIComponent(sessionId)}/report`,
  });
}

export interface SessionCleanupResult {
  deleted_count: number;
  remaining_count: number;
}

export function cleanupSessions(): Promise<SessionCleanupResult> {
  return apiCall({ command: 'cleanup_sessions', path: '/api/sessions/cleanup', init: { method: 'POST' } });
}
