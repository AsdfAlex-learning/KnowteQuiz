import { ref } from 'vue';
import { defineStore } from 'pinia';
import type { PromptTemplateSet } from '@/types/promptTemplates';
import { deletePromptTemplateSet, listPromptTemplateSets, savePromptTemplateSet } from '@/services/promptTemplates';

export const usePromptTemplatesStore = defineStore('promptTemplates', () => {
  const sets = ref<PromptTemplateSet[]>([]);
  const loading = ref(false);
  const loaded = ref(false);
  const error = ref<string | null>(null);

  async function loadSets() {
    loading.value = true;
    try {
      sets.value = await listPromptTemplateSets();
      error.value = null;
      loaded.value = true;
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e);
    } finally {
      loading.value = false;
    }
  }

  async function saveSet(template: PromptTemplateSet) {
    await savePromptTemplateSet(template);
    await loadSets();
  }

  async function removeSet(name: string) {
    await deletePromptTemplateSet(name);
    await loadSets();
  }

  return { sets, loading, loaded, error, loadSets, saveSet, removeSet };
});
