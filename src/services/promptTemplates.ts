import type { PromptTemplateSet } from '../types/promptTemplates';
import { apiCall, jsonPost } from './http';

export function listPromptTemplateSets(): Promise<PromptTemplateSet[]> {
  return apiCall<PromptTemplateSet[]>({ command: 'list_prompt_templates', path: '/api/prompt-templates' });
}

export function savePromptTemplateSet(template: PromptTemplateSet): Promise<boolean> {
  return apiCall<boolean>({
    command: 'save_prompt_template',
    args: { template },
    path: '/api/prompt-templates',
    init: jsonPost(template),
  });
}

export function deletePromptTemplateSet(name: string): Promise<boolean> {
  return apiCall<boolean>({
    command: 'delete_prompt_template',
    args: { name },
    path: `/api/prompt-templates/${encodeURIComponent(name)}`,
    init: { method: 'DELETE' },
  });
}
