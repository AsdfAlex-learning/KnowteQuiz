<template>
  <ExplorationChat v-if="explorationStore.session" />
  <div v-else class="h-full flex flex-col">
    <!-- Header -->
    <header class="px-6 py-5 border-b border-[var(--separator)] flex items-start justify-between gap-4">
      <div class="min-w-0">
        <h1 class="t-title-2 font-semibold text-[var(--label)]">
          {{ t('exploration.title') }}
        </h1>
        <p class="mt-1 t-footnote text-[var(--label-2)] max-w-xl leading-relaxed">
          {{ t('exploration.intro') }}
        </p>
      </div>
      <span
        class="badge shrink-0"
        :class="
          explorationStore.canStart
            ? 'bg-[var(--accent-soft)] text-[var(--accent-text)]'
            : 'bg-[var(--bg-cell)] text-[var(--label-2)]'
        "
      >
        {{
          explorationStore.canStart
            ? t('exploration.selected_count', { count: explorationStore.selectedCount })
            : t('exploration.none_selected')
        }}
      </span>
    </header>

    <!-- Onboarding -->
    <div class="flex-1 flex items-center justify-center px-6 py-8">
      <div class="w-full max-w-md space-y-6">
        <div
          v-if="explorationStore.resumeCandidates.length"
          class="rounded-[var(--radius-md)] border border-[var(--separator)] bg-[var(--bg-cell)] p-3 space-y-2"
        >
          <div class="flex items-start justify-between gap-2">
            <div>
              <p class="t-footnote font-medium text-[var(--label)]">
                {{
                  t('exploration.resume_title', {
                    count: explorationStore.resumeCandidates.length,
                  })
                }}
              </p>
              <p class="t-caption-2 text-[var(--label-2)]">
                {{ t('exploration.resume_hint') }}
              </p>
            </div>
            <button class="btn btn--plain btn--sm shrink-0" @click="explorationStore.dismissResume()">
              {{ t('exploration.resume_dismiss') }}
            </button>
          </div>
          <div
            v-for="row in explorationStore.resumeCandidates.slice(0, 3)"
            :key="row.id"
            class="flex items-center justify-between gap-2"
          >
            <div class="min-w-0">
              <p class="truncate t-caption-1 text-[var(--label)]">
                {{ row.title }}
              </p>
              <p class="t-caption-2 text-[var(--label-3)]">
                {{ formatUpdated(row.updated_at) }} ·
                {{ t('exploration.session_sources', { count: row.source_paths.length }) }}
              </p>
            </div>
            <button class="btn btn--tinted btn--sm shrink-0" @click="explorationStore.openSession(row.id)">
              {{ t('exploration.resume_open') }}
            </button>
          </div>
        </div>

        <ol class="space-y-4">
          <li v-for="(step, index) in steps" :key="index" class="flex items-start gap-3">
            <span
              class="shrink-0 w-6 h-6 rounded-full flex items-center justify-center t-caption-1 font-semibold mt-0.5"
              :class="
                index === 0 && explorationStore.canStart
                  ? 'bg-[var(--accent-fill)] text-[var(--accent-on)]'
                  : 'bg-[var(--bg-cell)] text-[var(--label-2)]'
              "
            >
              {{ index + 1 }}
            </span>
            <p class="t-footnote text-[var(--label-2)] leading-relaxed">
              {{ step }}
            </p>
          </li>
        </ol>

        <div class="space-y-2">
          <div class="flex items-center justify-between">
            <label for="exploration-baseline" class="t-footnote font-medium text-[var(--label)]">
              {{ t('exploration.baseline') }}
            </label>
            <span class="t-caption-1 font-mono text-[var(--label-2)]"> {{ baseline }} · {{ baselineLabel }} </span>
          </div>
          <input
            id="exploration-baseline"
            type="range"
            min="0"
            max="100"
            step="5"
            :value="baseline"
            class="w-full"
            @input="onBaselineInput"
            @change="persistBaseline"
          />
          <div class="flex justify-between t-caption-2 text-[var(--label-3)]">
            <span>{{ t('exploration.baseline_zero') }}</span>
            <span>{{ t('exploration.baseline_advanced') }}</span>
          </div>
          <p class="t-caption-2 text-[var(--label-3)]">
            {{ t('exploration.baseline_hint') }}
          </p>
        </div>

        <div class="pt-2 flex flex-col gap-3">
          <div class="flex items-center gap-3">
            <button
              class="btn btn--prominent"
              :disabled="!explorationStore.canStart"
              data-testid="start-exploration"
              @click="start"
            >
              {{ explorationStore.creating ? t('exploration.starting') : t('exploration.start') }}
            </button>
            <button v-if="!explorerStore.rootPath" class="btn btn--secondary" @click="explorerStore.chooseFolder()">
              {{ t('exploration.open_folder') }}
            </button>
            <button class="btn btn--secondary" @click="fileInput?.click()">
              {{ t('exploration.import_history') }}
            </button>
            <input
              ref="fileInput"
              type="file"
              accept=".md,.markdown,text/markdown"
              class="hidden"
              @change="handleImport"
            />
          </div>
          <p v-if="explorationStore.error" role="alert" class="t-caption-1 text-[var(--color-error)]">
            {{ explorationStore.error }}
          </p>
        </div>

        <details v-if="explorationStore.sessions.length" class="pt-1">
          <summary class="cursor-pointer t-caption-1 text-[var(--label-2)] hover:text-[var(--label)]">
            {{ t('exploration.history_title') }} ({{ explorationStore.sessions.length }})
          </summary>
          <div class="mt-2 space-y-1.5">
            <div
              v-for="row in explorationStore.sessions.slice(0, 10)"
              :key="row.id"
              class="flex items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--separator)] px-2 py-1.5"
            >
              <button class="min-w-0 text-left" @click="explorationStore.openSession(row.id)">
                <p class="truncate t-caption-1 text-[var(--label)]">
                  {{ row.title }}
                </p>
                <p class="t-caption-2 text-[var(--label-3)]">
                  {{ statusLabel(row.status) }} · {{ formatUpdated(row.updated_at) }}
                </p>
              </button>
              <button
                class="btn btn--plain btn--sm shrink-0 text-[var(--color-error)]"
                @click="handleDeleteSession(row.id)"
              >
                {{ t('exploration.history_delete') }}
              </button>
            </div>
          </div>
        </details>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { useExplorationStore } from '@/stores/exploration';
import { useExplorerStore } from '@/stores/explorer';
import { useReaderStore } from '@/stores/reader';
import { useSettingsStore } from '@/stores/settings';
import { useI18n } from '@/composables/useI18n';
import type { SessionStatus } from '@/types/exploration';
import ExplorationChat from './ExplorationChat.vue';

const explorationStore = useExplorationStore();
const explorerStore = useExplorerStore();
const readerStore = useReaderStore();
const settingsStore = useSettingsStore();
const { t } = useI18n();
const fileInput = ref<HTMLInputElement | null>(null);
const baseline = ref(50);
let baselineDirty = false;

onMounted(() => {
  const paths = [readerStore.currentNote?.path, explorerStore.selectedPath, ...explorationStore.selectedPaths].filter(
    (path): path is string => Boolean(path)
  );
  void explorationStore.tryAutoResume(paths);
});

function formatUpdated(value: string): string {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}

function statusLabel(status: SessionStatus): string {
  switch (status) {
    case 'initializing':
      return t('exploration.status_initialise');
    case 'awaiting_domain_confirm':
      return t('exploration.status_awaiting_domains');
    case 'active':
      return t('exploration.status_active');
    default:
      return t('exploration.status_completed');
  }
}

const steps = computed(() => [t('exploration.step_select'), t('exploration.step_graph'), t('exploration.step_learn')]);

const baselineLabel = computed(() => {
  if (baseline.value < 25) return t('exploration.baseline_zero');
  if (baseline.value < 50) return t('exploration.baseline_basic');
  if (baseline.value < 75) return t('exploration.baseline_solid');
  return t('exploration.baseline_advanced');
});

watch(
  () => settingsStore.settings.exploration?.default_baseline,
  (value) => {
    if (!baselineDirty && typeof value === 'number') {
      baseline.value = value;
    }
  },
  { immediate: true }
);

function onBaselineInput(event: Event) {
  baseline.value = Number((event.target as HTMLInputElement).value);
  baselineDirty = true;
}

async function persistBaseline() {
  baselineDirty = false;
  try {
    await settingsStore.queueUpdate((s) => {
      s.exploration.default_baseline = baseline.value;
    });
  } catch {
    // The settings store owns the user-visible error state.
  }
}

async function handleDeleteSession(sessionId: string) {
  if (!window.confirm(t('exploration.confirm_delete'))) return;
  await explorationStore.removeSession(sessionId);
}

async function start() {
  await persistBaseline();
  await explorationStore.startSession(undefined, baseline.value);
}

async function handleImport(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  try {
    const markdown = await file.text();
    await explorationStore.importHistory(markdown, file.name);
  } finally {
    input.value = '';
  }
}
</script>
