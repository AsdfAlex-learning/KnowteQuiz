/** A prompt template set: the four prompts used for quiz generation and
 * diagnosis. `builtin`/`customized` describe provenance: built-ins live in the
 * backend binary, `customized` means the user has saved an override or custom
 * set with this name. */
export interface PromptTemplateSet {
  name: string;
  label: string;
  description: string;
  quiz_template: string;
  diagnosis_initial_template: string;
  diagnosis_followup_template: string;
  diagnosis_report_template: string;
  builtin: boolean;
  customized: boolean;
}

/** The four editable templates inside one set. */
export type PromptTemplateKind =
  'quiz_template' | 'diagnosis_initial_template' | 'diagnosis_followup_template' | 'diagnosis_report_template';

export const PROMPT_TEMPLATE_KINDS: readonly PromptTemplateKind[] = [
  'quiz_template',
  'diagnosis_initial_template',
  'diagnosis_followup_template',
  'diagnosis_report_template',
];

/** Placeholders each template may reference, for the editor's hint chips. */
export const PROMPT_TEMPLATE_VARS: Record<PromptTemplateKind, readonly string[]> = {
  quiz_template: ['note_content', 'question_types', 'count', 'difficulty', 'language'],
  diagnosis_initial_template: ['note_content', 'question', 'correct_answer', 'user_answer', 'user_reasoning'],
  diagnosis_followup_template: ['topic', 'previous_diagnosis_json', 'user_follow_up_answer'],
  diagnosis_report_template: ['diagnosis_conversation_json', 'note_content'],
};
