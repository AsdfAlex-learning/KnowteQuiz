<template>
  <div class="h-full flex flex-col">
    <!-- Toolbar -->
    <div class="px-3 py-2 border-b border-[var(--separator)] flex items-center gap-2">
      <span class="t-caption-1 font-semibold text-[var(--label-2)]">
        {{ t('llm_runs.title') }}
      </span>
      <span class="t-caption-2 text-[var(--label-3)]">
        {{ t('llm_runs.items_count', { count: runs.length }) }}
      </span>
      <button
        class="btn btn--plain btn--sm ml-auto"
        :disabled="loading"
        :title="t('llm_runs.refresh')"
        @click="loadRuns"
      >
        {{ t('llm_runs.refresh') }}
      </button>
    </div>

    <div
      v-if="error"
      role="alert"
      class="px-3 py-2 t-caption-1 text-[var(--color-error)] border-b border-[var(--separator)]"
    >
      {{ error }}
    </div>

    <!-- List -->
    <div class="flex-1 overflow-y-auto">
      <div v-if="loading && runs.length === 0" class="p-6 text-center t-caption-1 text-[var(--label-3)]">
        {{ t('common.loading') }}
      </div>
      <div v-else-if="runs.length === 0" class="p-6 text-center">
        <p class="t-footnote text-[var(--label-2)]">{{ t('llm_runs.empty') }}</p>
        <p class="mt-1 t-caption-1 text-[var(--label-3)]">{{ t('llm_runs.empty_hint') }}</p>
      </div>
      <div v-else>
        <div v-for="run in runs" :key="run.id" class="border-b border-[var(--separator)]">
          <!-- Row -->
          <button
            type="button"
            class="w-full px-3 py-2 flex items-center gap-2 text-left cursor-pointer hover:bg-[var(--fill-2)] transition-colors"
            data-testid="llm-run-row"
            :aria-expanded="expandedId === run.id"
            @click="toggleExpand(run.id)"
          >
            <span class="badge shrink-0" :class="kindBadgeClass(run.kind)">
              {{ kindLabel(run.kind) }}
            </span>
            <span class="t-caption-2 text-[var(--label-3)] font-mono">
              {{ formatTime(run.ts_start) }}
            </span>
            <span class="ml-auto flex items-center gap-2 t-caption-2 font-mono">
              <span class="text-[var(--label-2)]">{{ formatDuration(run.duration_ms) }}</span>
              <span v-if="run.usage" class="text-[var(--label-3)]" :title="usageTitle(run)">
                {{ run.usage.total_tokens ?? '—' }}t
              </span>
              <span v-else class="text-[var(--label-3)]" :title="t('llm_runs.usage_unavailable')">—</span>
              <span
                class="w-1.5 h-1.5 rounded-full"
                :class="run.error ? 'bg-[var(--color-error)]' : 'bg-[var(--color-success)]'"
              />
            </span>
          </button>

          <!-- Expanded detail -->
          <div v-if="expandedId === run.id" class="px-3 pb-3 space-y-2">
            <div v-if="expandedError" role="alert" class="t-caption-2 text-[var(--color-error)]">
              {{ expandedError }}
            </div>
            <div v-else-if="contentLoading" class="t-caption-2 text-[var(--label-3)]">
              {{ t('common.loading') }}
            </div>
            <template v-else-if="expandedRecord">
              <!-- Request params -->
              <div class="rounded-[var(--radius-md)] bg-[var(--fill-2)] p-2">
                <div class="flex items-center justify-between mb-1">
                  <span class="t-caption-2 font-semibold text-[var(--label-3)]">
                    {{ t('llm_runs.request_params') }}
                  </span>
                  <span class="t-caption-2 text-[var(--label-3)] font-mono">
                    {{ expandedRecord.endpoint_host }}
                  </span>
                </div>
                <pre class="t-caption-2 font-mono text-[var(--label-2)] whitespace-pre-wrap break-all">{{
                  paramsText
                }}</pre>
              </div>

              <!-- Prompt -->
              <div class="rounded-[var(--radius-md)] bg-[var(--fill-2)] p-2">
                <div class="flex items-center justify-between mb-1">
                  <span class="t-caption-2 font-semibold text-[var(--label-3)]">
                    {{ t('llm_runs.prompt') }}
                  </span>
                  <button class="btn btn--plain btn--sm" @click.stop="copy(promptText, 'prompt')">
                    {{ copied === 'prompt' ? t('llm_runs.copied') : t('llm_runs.copy') }}
                  </button>
                </div>
                <pre
                  class="t-caption-2 font-mono text-[var(--label-2)] whitespace-pre-wrap break-all max-h-48 overflow-y-auto"
                  >{{ promptText || t('llm_runs.not_recorded') }}</pre>
              </div>

              <!-- Raw response -->
              <div class="rounded-[var(--radius-md)] bg-[var(--fill-2)] p-2">
                <div class="flex items-center justify-between mb-1">
                  <span class="t-caption-2 font-semibold text-[var(--label-3)]">
                    {{ t('llm_runs.response') }}
                  </span>
                  <button class="btn btn--plain btn--sm" @click.stop="copy(responseText, 'response')">
                    {{ copied === 'response' ? t('llm_runs.copied') : t('llm_runs.copy') }}
                  </button>
                </div>
                <pre
                  class="t-caption-2 font-mono text-[var(--label-2)] whitespace-pre-wrap break-all max-h-48 overflow-y-auto"
                  >{{ responseText || t('llm_runs.not_recorded') }}</pre>
              </div>
            </template>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { getLlmRun, getRunContent, listLlmRuns } from '@/services/llmRuns';
import type { LlmRunKind, LlmRunRecord, LlmRunSummary } from '@/types/llmRun';
import { useI18n } from '@/composables/useI18n';

const { t } = useI18n();

const runs = ref<LlmRunSummary[]>([]);
const loading = ref(false);
const error = ref<string | null>(null);

const expandedId = ref<string | null>(null);
const expandedRecord = ref<LlmRunRecord | null>(null);
const expandedError = ref<string | null>(null);
const contentLoading = ref(false);
const promptText = ref('');
const responseText = ref('');
const copied = ref<'prompt' | 'response' | null>(null);

const paramsText = computed(() => {
  const params = expandedRecord.value?.request_params;
  if (params === undefined || params === null) return t('llm_runs.not_recorded');
  try {
    return JSON.stringify(params, null, 2);
  } catch {
    return String(params);
  }
});

async function loadRuns() {
  loading.value = true;
  error.value = null;
  try {
    runs.value = await listLlmRuns({ limit: 100 });
  } catch (e) {
    error.value = String(e);
  } finally {
    loading.value = false;
  }
}

async function toggleExpand(id: string) {
  if (expandedId.value === id) {
    expandedId.value = null;
    expandedRecord.value = null;
    contentLoading.value = false;
    return;
  }
  expandedId.value = id;
  expandedRecord.value = null;
  expandedError.value = null;
  promptText.value = '';
  responseText.value = '';
  copied.value = null;
  contentLoading.value = true;
  try {
    const record = await getLlmRun(id);
    if (expandedId.value !== id) return;
    expandedRecord.value = record;
    const [prompt, response] = await Promise.all([getRunContent(id, 'prompt'), getRunContent(id, 'response')]);
    if (expandedId.value !== id) return;
    promptText.value = prompt;
    responseText.value = response;
  } catch (e) {
    if (expandedId.value === id) expandedError.value = String(e);
  } finally {
    if (expandedId.value === id) contentLoading.value = false;
  }
}

async function copy(text: string, which: 'prompt' | 'response') {
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    copied.value = which;
    setTimeout(() => {
      if (copied.value === which) copied.value = null;
    }, 1500);
  } catch {
    // Clipboard unavailable (e.g. insecure context) — silently ignore.
  }
}

function kindBadgeClass(kind: LlmRunKind): string {
  switch (kind) {
    case 'quiz':
      return 'badge--info';
    case 'quiz_fixup':
      return 'badge--warning';
    case 'diagnosis_initial':
    case 'diagnosis_followup':
    case 'diagnosis_report':
      return 'badge--success';
    default:
      return '';
  }
}

function kindLabel(kind: LlmRunKind): string {
  return t(`llm_runs.kind_${kind}`);
}

function formatTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleTimeString();
}

function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  return `${(ms / 1000).toFixed(1)}s`;
}

function usageTitle(run: LlmRunSummary): string {
  const u = run.usage;
  if (!u) return '';
  return t('llm_runs.usage_title', {
    prompt: u.prompt_tokens ?? '—',
    completion: u.completion_tokens ?? '—',
    total: u.total_tokens ?? '—',
    source: run.usage_source,
  });
}

onMounted(loadRuns);
</script>
