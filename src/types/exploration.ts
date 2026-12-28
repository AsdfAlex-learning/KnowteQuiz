import type { WhiteboardBlock } from './whiteboard';

export type SessionStatus = 'initializing' | 'awaiting_domain_confirm' | 'active' | 'completed';
export type SessionOrigin = { kind: 'new' } | { kind: 'imported'; source_path: string };

export type Verdict = 'correct' | 'partial' | 'wrong' | 'unknown';

export type NextAction = 'question' | 'hint' | 'advance' | 'complete';

export interface SourceRef {
  note_path: string;
  heading?: string | null;
  snippet: string;
}

/** Per-note extraction from the map stage of initialization. */
export interface NoteDigest {
  path: string;
  title: string;
  headings: string[];
  summary: string;
  key_terms: string[];
  domain_guess: string;
}

export interface Concept {
  id: string;
  title: string;
  summary: string;
  depth: number;
  prereqs: string[];
  source_refs: SourceRef[];
  covered: boolean;
}

export interface Domain {
  id: string;
  title: string;
  concept_ids: string[];
}

export interface KnowledgeGraph {
  concepts: Concept[];
  domains: Domain[];
  root_order: string[];
  domains_confirmed: boolean;
}

export interface Question {
  prompt_md: string;
  hint_used: boolean;
}

export interface TurnResult {
  verdict: Verdict;
  feedback_md: string;
  next_action: NextAction;
  hint?: string | null;
}

export interface WhiteboardStep {
  id: string;
  concept_id: string;
  title: string;
  /** Typed content blocks; the backend always normalises legacy `content_md`
   * into blocks, but the field stays optional for robustness. */
  blocks?: WhiteboardBlock[];
  /** Legacy single-Markdown shape, kept for older payloads. */
  content_md?: string;
  group_index: number;
}

/** Blocks to render for a whiteboard step, folding the legacy shape into one
 * Markdown block so callers never branch on the stored format. */
export function whiteboardBlocksOf(step: WhiteboardStep): WhiteboardBlock[] {
  if (step.blocks?.length) return step.blocks;
  const legacy = step.content_md?.trim();
  return legacy ? [{ type: 'markdown', md: legacy }] : [];
}

/** A `/btw` question and answer, kept outside the learning timeline. */
export interface AsideTurn {
  id: string;
  question: string;
  answer_md: string;
  group_index: number;
  created_at: string;
}

export interface TurnGroup {
  concept_id: string;
  question: Question;
  answer?: string | null;
  result?: TurnResult | null;
  whiteboard?: WhiteboardStep | null;
  covered_after: string[];
}

export interface ExplorationSession {
  id: string;
  title: string;
  format_version: number;
  created_at: string;
  updated_at: string;
  status: SessionStatus;
  origin: SessionOrigin;
  /** 0-100 baseline chosen before initialization (0 = from zero). */
  baseline: number;
  source_paths: string[];
  source_digests?: NoteDigest[];
  graph: KnowledgeGraph;
  groups: TurnGroup[];
  active_group: number;
  asides?: AsideTurn[];
  skipped?: string[];
  domain_warning?: string | null;
  completed_early: boolean;
}

export interface ExplorationSessionSummary {
  id: string;
  title: string;
  status: SessionStatus;
  created_at: string;
  updated_at: string;
  source_paths: string[];
  concepts_total: number;
  concepts_covered: number;
  group_count: number;
  completed_early: boolean;
}

export interface CreateExplorationSessionRequest {
  source_paths: string[];
  title?: string;
  /** 0-100; omitted uses the neutral midpoint. */
  baseline?: number;
}

export interface ConfirmExplorationDomainsRequest {
  domains: Domain[];
}

export interface AskExplorationRequest {
  answer: string;
}

export type ExplorationStreamEvent =
  | { event: 'phase'; data: { phase: string } }
  | { event: 'domain_warning'; data: { domains: Domain[]; warning: string } }
  | { event: 'graph_ready'; data: { graph: KnowledgeGraph } }
  | { event: 'error'; data: { message: string } }
  | { event: 'done'; data: { session_id: string } };

export interface ExplorationExportResult {
  path: string;
  file_name: string;
  markdown: string;
}

export interface ImportExplorationRequest {
  markdown: string;
  source_name?: string | null;
}
