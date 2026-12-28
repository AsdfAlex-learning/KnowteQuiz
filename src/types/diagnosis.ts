import type { WhiteboardBlock } from './whiteboard';

export interface BlindSpot {
  tag: string;
  severity: string;
  description: string;
  note_reference: string;
  suggestion: string;
}

export interface DiagnosisRound {
  role: 'ai' | 'user';
  content: string;
  blind_spots: BlindSpot[];
  follow_up?: string;
  /** Optional whiteboard blocks attached to this turn's explanation; present
   * only when the agent judged a visual explanation necessary. */
  whiteboard_blocks?: WhiteboardBlock[];
}

export interface DiagnosisReport {
  summary: string;
  blind_spots: BlindSpot[];
  overall_level: string;
  next_steps: string[];
}

export interface DiagnosisSession {
  session_id: string;
  question: string;
  user_answer: string;
  user_reasoning: string;
  note_path: string;
  conversation: DiagnosisRound[];
  current_round: number;
  max_rounds: number;
  final_report?: DiagnosisReport;
}

/** Payload of a `follow_up` diagnosis stream event. */
export interface DiagnosisFollowUpData {
  question: string;
  blind_spots: BlindSpot[];
  whiteboard_blocks?: WhiteboardBlock[];
}

export type DiagnosisEvent =
  | { event: 'phase'; data: { phase: string } }
  | { event: 'initial'; data: DiagnosisRound }
  | { event: 'follow_up'; data: DiagnosisFollowUpData }
  | { event: 'report'; data: DiagnosisReport }
  | { event: 'error'; data: { message: string } };
