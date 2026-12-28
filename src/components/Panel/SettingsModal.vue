<template>
  <Teleport to="body">
    <Transition name="modal">
      <div
        v-if="modelValue"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/30"
        @mousedown.self="$emit('update:modelValue', false)"
      >
        <div
          ref="dialogRef"
          role="dialog"
          aria-modal="true"
          aria-labelledby="settings-modal-title"
          tabindex="-1"
          class="relative flex flex-col w-full max-w-xl max-h-[85vh] bg-[var(--bg-cell)] rounded-[var(--radius-sheet)] border border-[var(--separator)] shadow-[var(--shadow-lg)] focus:outline-none overflow-hidden"
        >
          <!-- Header -->
          <div class="flex items-center justify-between px-5 py-3 border-b border-[var(--separator)]">
            <h2 id="settings-modal-title" class="t-title-3 text-[var(--label)]">
              {{ t('settings_page.title') }}
            </h2>
            <button class="btn btn--icon" :aria-label="t('common.close')" @click="$emit('update:modelValue', false)">
              <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8">
                <path d="M4 4l8 8M12 4l-8 8" />
              </svg>
            </button>
          </div>

          <!-- Tabs -->
          <div class="px-5 pt-3">
            <div class="segmented" role="tablist">
              <button
                v-for="tab in tabs"
                :key="tab.key"
                role="tab"
                class="flex-1"
                :aria-selected="activeTab === tab.key"
                :aria-pressed="activeTab === tab.key"
                @click="activeTab = tab.key"
              >
                {{ tab.label }}
              </button>
            </div>
          </div>

          <!-- Body (scrollable) -->
          <div class="flex-1 overflow-y-auto px-5 py-4 space-y-5">
            <!-- General Tab -->
            <template v-if="activeTab === 'general'">
              <!-- Language settings -->
              <div class="space-y-2">
                <h3 class="t-caption-1 font-semibold text-[var(--label-2)] px-1">
                  {{ t('settings_page.language') }}
                </h3>
                <div class="grid grid-cols-2 gap-3">
                  <div class="space-y-1">
                    <label for="settings-ui-language" class="t-caption-1 text-[var(--label-2)]">{{
                      t('settings_page.ui_language')
                    }}</label>
                    <select
                      id="settings-ui-language"
                      :value="localSettings.ui_language"
                      class="field w-full"
                      @change="handleLanguageChange"
                    >
                      <option v-for="loc in availableLocales" :key="loc.value" :value="loc.value">
                        {{ loc.label }}
                      </option>
                    </select>
                  </div>
                  <div class="space-y-1">
                    <label for="settings-quiz-language" class="t-caption-1 text-[var(--label-2)]">{{
                      t('settings_page.quiz_language')
                    }}</label>
                    <select
                      id="settings-quiz-language"
                      :value="localSettings.quiz.default_language"
                      class="field w-full"
                      @change="handleQuizLanguageChange"
                    >
                      <option value="zh">中文</option>
                      <option value="en">English</option>
                      <option value="ja">日本語</option>
                      <option value="ko">한국어</option>
                    </select>
                  </div>
                </div>
              </div>

              <div class="border-t border-[var(--separator)]" />

              <!-- LLM Config -->
              <LLMConfigForm :llm="localSettings.llm" @update:llm="updateLLM" />

              <div class="border-t border-[var(--separator)]" />

              <!-- Quiz Defaults -->
              <QuizDefaultsForm :model-value="localSettings.quiz" @update:model-value="updateQuiz" />

              <div class="border-t border-[var(--separator)]" />

              <!-- Whiteboard -->
              <div class="space-y-2">
                <h3 class="t-caption-1 font-semibold text-[var(--label-2)] px-1">
                  {{ t('settings_page.whiteboard_section') }}
                </h3>
                <label class="block">
                  <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{
                    t('settings_page.whiteboard_detail')
                  }}</span>
                  <select
                    :value="localSettings.whiteboard.detail"
                    class="field w-full"
                    data-testid="whiteboard-detail"
                    @change="handleWhiteboardDetailChange"
                  >
                    <option value="concise">{{ t('settings_page.whiteboard_detail_concise') }}</option>
                    <option value="standard">{{ t('settings_page.whiteboard_detail_standard') }}</option>
                    <option value="detailed">{{ t('settings_page.whiteboard_detail_detailed') }}</option>
                  </select>
                  <span class="t-caption-2 text-[var(--label-3)] mt-1 block">{{
                    t('settings_page.whiteboard_detail_hint')
                  }}</span>
                </label>
              </div>

              <div class="border-t border-[var(--separator)]" />

              <!-- Data Management -->
              <div class="space-y-3">
                <h3 class="t-caption-1 font-semibold text-[var(--label-2)] px-1">
                  {{ t('settings_page.data_files') }}
                </h3>

                <div class="flex gap-2">
                  <button class="btn btn--prominent flex-1" :disabled="testing" @click="handleTestConnection">
                    {{ testing ? t('settings_page.testing') : t('settings_page.test_connection') }}
                  </button>
                  <button class="btn btn--secondary flex-1" :disabled="probing" @click="handleProbeLlm">
                    {{ probing ? t('settings_page.probing') : t('settings_page.probe_llm') }}
                  </button>
                </div>

                <div
                  v-if="connectionResult !== null"
                  role="status"
                  class="flex items-center gap-2 t-caption-1 px-3 py-2 rounded-[var(--radius-md)]"
                  :class="
                    connectionResult.ok
                      ? 'bg-[var(--accent-green)]/10 text-[var(--color-success)]'
                      : 'bg-[var(--color-error)]/10 text-[var(--color-error)]'
                  "
                >
                  <span>{{
                    connectionResult.ok
                      ? '\u2713 ' + t('settings_page.connected')
                      : '\u2717 ' + connectionResult.message
                  }}</span>
                </div>

                <div
                  v-if="settingsStore.llmCapabilities"
                  class="rounded-[var(--radius-lg)] bg-[var(--fill-2)] p-3 space-y-1"
                >
                  <p class="t-caption-1 font-medium text-[var(--label)]">
                    {{ t('settings_page.model') }}: {{ settingsStore.llmCapabilities.default_model }}
                  </p>
                  <p class="t-caption-1 text-[var(--label-2)]">
                    {{ t('settings_page.streaming') }}:
                    {{
                      settingsStore.llmCapabilities.supports_streaming
                        ? '✓ ' + t('common.confirm')
                        : '✗ ' + t('common.cancel')
                    }}
                  </p>
                  <p class="t-caption-1 text-[var(--label-2)]">
                    {{ t('settings_page.json_object') }}:
                    {{
                      settingsStore.llmCapabilities.supports_response_format
                        ? '✓ ' + t('common.confirm')
                        : '✗ ' + t('common.cancel')
                    }}
                  </p>
                  <p
                    v-if="settingsStore.llmCapabilities.available_models.length > 0"
                    class="t-caption-1 text-[var(--label-2)] mt-1"
                  >
                    {{ t('settings_page.available_models') }}:
                    {{ settingsStore.llmCapabilities.available_models.join(', ') }}
                  </p>
                </div>
                <div v-if="settingsStore.probeErr" role="alert" class="t-caption-1 text-[var(--color-error)]">
                  {{ settingsStore.probeErr }}
                </div>

                <div class="flex gap-2">
                  <button class="btn btn--secondary flex-1" :disabled="backingUp" @click="handleBackup">
                    {{ backingUp ? t('settings_page.backing_up') : t('settings_page.backup') }}
                  </button>
                  <button class="btn btn--secondary flex-1" :disabled="restoring" @click="handleRestore">
                    {{ restoring ? t('settings_page.restoring') : t('settings_page.restore') }}
                  </button>
                </div>

                <button
                  class="btn btn--secondary btn--block"
                  :disabled="settingsStore.isCleaningUp"
                  @click="handleCleanupSessions"
                >
                  {{
                    settingsStore.isCleaningUp ? t('settings_page.cleaning_up') : t('settings_page.cleanup_sessions')
                  }}
                </button>

                <div
                  v-if="settingsStore.cleanupResult"
                  class="rounded-[var(--radius-lg)] bg-[var(--accent-green)]/10 p-3"
                >
                  <p class="t-caption-1 font-medium text-[var(--color-success)]">
                    {{ t('settings_page.removed_sessions', { count: settingsStore.cleanupResult.deleted_count }) }}
                  </p>
                  <p class="mt-1 t-caption-1 text-[var(--label-2)]">
                    {{ t('settings_page.kept_sessions', { count: settingsStore.cleanupResult.remaining_count }) }}
                  </p>
                </div>

                <div v-if="settingsStore.cleanupErr" role="alert" class="t-caption-1 text-[var(--color-error)]">
                  {{ settingsStore.cleanupErr }}
                </div>

                <div
                  v-if="settingsStore.lastBackupResult"
                  class="rounded-[var(--radius-lg)] bg-[var(--accent-green)]/10 p-3"
                >
                  <p class="t-caption-1 font-medium text-[var(--color-success)]">
                    {{ t('settings_page.backed_up_files', { count: settingsStore.lastBackupResult.files.length }) }}
                  </p>
                  <p class="mt-1 truncate t-caption-1 text-[var(--label-2)]">
                    {{ backupFolderName(settingsStore.lastBackupResult.backup_dir) }}
                  </p>
                </div>

                <div
                  v-if="settingsStore.lastRestoreResult"
                  class="rounded-[var(--radius-lg)] bg-[var(--accent-green)]/10 p-3"
                >
                  <p class="t-caption-1 font-medium text-[var(--color-success)]">
                    {{ t('settings_page.restored_files', { count: settingsStore.lastRestoreResult.files.length }) }}
                  </p>
                  <p class="mt-1 truncate t-caption-1 text-[var(--label-2)]">
                    {{ backupFolderName(settingsStore.lastRestoreResult.backup_dir) }}
                  </p>
                </div>

                <!-- Data Files -->
                <div class="space-y-2 rounded-[var(--radius-lg)] bg-[var(--fill-2)] p-3">
                  <div class="flex items-center justify-between gap-3">
                    <div class="min-w-0">
                      <p v-if="settingsStore.dataStatus" class="mt-1 truncate t-caption-1 text-[var(--label-2)]">
                        {{ settingsStore.dataStatus.data_dir }}
                      </p>
                    </div>
                    <div class="flex items-center gap-1">
                      <button class="btn btn--plain btn--sm" @click="handleOpenDataDir">
                        {{ t('settings_page.open_data_dir') }}
                      </button>
                      <button class="btn btn--plain btn--sm" @click="settingsStore.loadDataStatus()">
                        {{ t('settings_page.refresh') }}
                      </button>
                    </div>
                  </div>

                  <div v-if="settingsStore.dataStatus" class="space-y-1">
                    <div
                      v-for="file in settingsStore.dataStatus.files"
                      :key="file.name"
                      class="grid grid-cols-[minmax(0,1fr)_auto] gap-x-2 gap-y-0.5 t-caption-1"
                    >
                      <span class="truncate text-[var(--label)]">{{ file.name }}</span>
                      <span :class="file.exists ? 'text-[var(--label-2)]' : 'text-[var(--color-error)]'">
                        {{ file.exists ? formatFileSize(file.size_bytes) : t('common.missing') }}
                      </span>
                      <span
                        v-if="file.exists && file.modified_at"
                        class="col-span-2 truncate text-[length:var(--text-caption-2)] text-[var(--label-3)]"
                      >
                        {{ formatModifiedAt(file.modified_at) }}
                      </span>
                    </div>
                  </div>

                  <p
                    v-else-if="settingsStore.dataStatusError"
                    role="alert"
                    class="t-caption-1 text-[var(--color-error)]"
                  >
                    {{ settingsStore.dataStatusError }}
                  </p>
                  <p v-if="settingsStore.openDirErr" role="alert" class="t-caption-1 text-[var(--color-error)]">
                    {{ settingsStore.openDirErr }}
                  </p>
                </div>

                <div
                  v-if="settingsStore.error"
                  role="alert"
                  class="rounded-[var(--radius-lg)] border border-[var(--color-error)]/40 bg-[var(--color-error)]/10 p-3"
                >
                  <p class="t-caption-1 font-medium text-[var(--color-error)]">
                    {{ t('settings_page.settings_error') }}
                  </p>
                  <p class="mt-1 t-caption-1 leading-relaxed text-[var(--label-2)]">
                    {{ settingsStore.error }}
                  </p>
                  <button
                    class="btn btn--secondary btn--sm mt-2"
                    :disabled="settingsStore.loading"
                    @click="handleReloadSettings"
                  >
                    {{ t('settings_page.reload_settings') }}
                  </button>
                </div>
              </div>
            </template>

            <!-- Appearance Tab -->
            <template v-if="activeTab === 'appearance'">
              <AppearanceSettings :model-value="localSettings.theme_config" @update:model-value="updateThemeConfig" />
            </template>
          </div>

          <!-- Footer -->
          <div
            class="flex items-center justify-end gap-2 px-5 py-3 border-t border-[var(--separator)] bg-[var(--bg-cell)]"
          >
            <button class="btn btn--plain" @click="$emit('update:modelValue', false)">
              {{ t('common.cancel') }}
            </button>
            <button class="btn btn--prominent" :disabled="saving" @click="handleSaveAndQuit">
              {{ saving ? t('settings_page.saving') : t('settings_page.save') }}
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, reactive, watch, onMounted, onUnmounted, nextTick, computed } from 'vue';
import { useSettingsStore } from '@/stores/settings';
import { useI18n } from '@/composables/useI18n';
import LLMConfigForm from './LLMConfigForm.vue';
import QuizDefaultsForm from './QuizDefaultsForm.vue';
import AppearanceSettings from './AppearanceSettings.vue';
import type {
  ConnectionTestResult,
  Settings,
  SettingsLLM,
  SettingsQuiz,
  ThemeConfig,
  WhiteboardDetail,
} from '@/types/settings';

const props = defineProps<{
  modelValue: boolean;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
}>();

const settingsStore = useSettingsStore();
const { t, availableLocales } = useI18n();

const activeTab = ref('general');

const tabs = computed(() => [
  { key: 'general', label: t('settings_page.general_tab') },
  { key: 'appearance', label: t('settings_page.appearance_tab') },
]);

// Local copy for buffering changes
const localSettings = reactive<Settings>(JSON.parse(JSON.stringify(settingsStore.settings)));
/** Snapshot of runtime-owned fields when the dialog opened; used to preserve
 * concurrent workspace/layout/video changes instead of overwriting them. */
const baselineSettings = ref<Settings | null>(null);

// ── Dialog semantics: Esc to close, initial focus, and a Tab focus trap ────
const dialogRef = ref<HTMLElement | null>(null);
const FOCUSABLE_SELECTOR = 'a[href], button:not([disabled]), textarea, input, select, [tabindex]:not([tabindex="-1"])';

function focusFirstInDialog() {
  const dialog = dialogRef.value;
  if (!dialog) return;
  const first = dialog.querySelector<HTMLElement>(FOCUSABLE_SELECTOR);
  (first ?? dialog).focus();
}

function trapTabFocus(e: KeyboardEvent) {
  const dialog = dialogRef.value;
  if (!dialog) return;
  const focusables = Array.from(dialog.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR));
  if (focusables.length === 0) return;
  const first = focusables[0];
  const last = focusables[focusables.length - 1];
  const active = document.activeElement;
  const inside = active instanceof Node && dialog.contains(active);
  if (e.shiftKey && (active === first || !inside)) {
    e.preventDefault();
    last.focus();
  } else if (!e.shiftKey && (active === last || !inside)) {
    e.preventDefault();
    first.focus();
  }
}

function handleDialogKeydown(e: KeyboardEvent) {
  if (!props.modelValue) return;
  if (e.key === 'Escape') {
    e.preventDefault();
    emit('update:modelValue', false);
  } else if (e.key === 'Tab') {
    trapTabFocus(e);
  }
}

const connectionResult = ref<ConnectionTestResult | null>(null);
/** Element focused before the dialog opened, so closing can hand focus back. */
const previouslyFocused = ref<HTMLElement | null>(null);

// Sync when modal opens (immediate covers mount-while-open in tests)
watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      previouslyFocused.value = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      // A result from a previous session no longer describes the config on screen.
      connectionResult.value = null;
      Object.assign(localSettings, JSON.parse(JSON.stringify(settingsStore.settings)));
      baselineSettings.value = JSON.parse(JSON.stringify(settingsStore.settings));
      void nextTick(focusFirstInDialog);
    } else if (previouslyFocused.value) {
      previouslyFocused.value.focus();
      previouslyFocused.value = null;
    }
  },
  { immediate: true }
);

onMounted(() => {
  window.addEventListener('keydown', handleDialogKeydown);
  settingsStore.loadDataStatus();
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleDialogKeydown);
});

const testing = ref(false);
const backingUp = ref(false);
const restoring = ref(false);
const probing = ref(false);
const saving = ref(false);
/**
 * The base_url that most recently passed a connection test this session.
 * Verification is only recorded for a config that was actually tested, so
 * merely having a URL in the field never reads as "ready".
 */
const testedUrl = ref<string | null>(null);

function updateLLM(llm: SettingsLLM) {
  localSettings.llm = llm;
}

function updateQuiz(quiz: SettingsQuiz) {
  localSettings.quiz = quiz;
}

function updateThemeConfig(themeConfig: ThemeConfig) {
  localSettings.theme_config = themeConfig;
}

function handleWhiteboardDetailChange(e: Event) {
  const target = e.target as HTMLSelectElement;
  localSettings.whiteboard.detail = target.value as WhiteboardDetail;
}

function handleLanguageChange(e: Event) {
  const target = e.target as HTMLSelectElement;
  // Buffer only: Cancel must leave the current language untouched.
  localSettings.ui_language = target.value;
}

function handleQuizLanguageChange(e: Event) {
  const target = e.target as HTMLSelectElement;
  localSettings.quiz.default_language = target.value;
}

async function handleTestConnection() {
  testing.value = true;
  connectionResult.value = null;
  try {
    // Probe the edited-but-unsaved config directly; saved settings stay untouched.
    connectionResult.value = await settingsStore.testConnection(localSettings.llm);
    if (connectionResult.value.ok) {
      testedUrl.value = localSettings.llm.base_url;
    }
  } catch {
    connectionResult.value = {
      ok: false,
      kind: 'network',
      message: t('settings_page.connection_failed'),
      status: null,
    };
  } finally {
    testing.value = false;
  }
}

async function handleSaveAndQuit() {
  saving.value = true;
  try {
    // Resolve verification state for the config we are about to save:
    //  - just tested this exact URL this session -> verified now
    //  - URL changed since the last test        -> verification is void
    //  - URL untouched                          -> keep the stored verdict
    if (testedUrl.value === localSettings.llm.base_url) {
      localSettings.llm.verified_at = new Date().toISOString();
    } else if (localSettings.llm.base_url !== settingsStore.settings.llm.base_url) {
      localSettings.llm.verified_at = null;
    }

    // Apply only the fields this dialog owns. Workspace/layout/exploration/
    // CORS and the video runtime fields can be changed by background writers
    // while the modal is open; a full-tree assignment would revert them.
    await settingsStore.queueUpdate((s) => {
      const next = JSON.parse(JSON.stringify(localSettings)) as Settings;
      const baseline = baselineSettings.value;
      next.workspace = s.workspace;
      next.ui.layout = s.ui.layout;
      next.ui.last_mode = s.ui.last_mode;
      next.exploration = s.exploration;
      next.cors = s.cors;
      next.theme_config.video_time = s.theme_config.video_time;
      if (baseline && next.theme_config.video_playing === baseline.theme_config.video_playing) {
        next.theme_config.video_playing = s.theme_config.video_playing;
      }
      Object.assign(s, next);
    });
    emit('update:modelValue', false);
  } catch {
    // The store owns the user-visible error state.
  } finally {
    saving.value = false;
  }
}

async function handleBackup() {
  backingUp.value = true;
  try {
    await settingsStore.backupDataNow();
  } catch {
    // The store owns the user-visible error state.
  } finally {
    backingUp.value = false;
  }
}

async function handleReloadSettings() {
  await settingsStore.loadSettings();
  Object.assign(localSettings, JSON.parse(JSON.stringify(settingsStore.settings)));
  baselineSettings.value = JSON.parse(JSON.stringify(settingsStore.settings));
}

async function handleRestore() {
  if (!window.confirm(t('settings_page.confirm_restore'))) {
    return;
  }
  restoring.value = true;
  try {
    await settingsStore.restoreLatestBackupNow();
    // Reload local settings after restore and reset the diff baseline so a
    // subsequent save cannot merge stale pre-restore fields back in.
    Object.assign(localSettings, JSON.parse(JSON.stringify(settingsStore.settings)));
    baselineSettings.value = JSON.parse(JSON.stringify(settingsStore.settings));
  } catch {
    // The store owns the user-visible error state.
  } finally {
    restoring.value = false;
  }
}

async function handleOpenDataDir() {
  await settingsStore.openDataDirNow();
}

async function handleCleanupSessions() {
  await settingsStore.cleanupSessionsNow();
}

async function handleProbeLlm() {
  probing.value = true;
  try {
    await settingsStore.probeLlmNow();
  } finally {
    probing.value = false;
  }
}
function formatFileSize(sizeBytes: number): string {
  if (sizeBytes < 1024) return `${sizeBytes} B`;
  return `${Math.round(sizeBytes / 1024)} KB`;
}

function backupFolderName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() || path;
}

function formatModifiedAt(value: string): string {
  return value.slice(0, 16).replace('T', ' ');
}
</script>

<style scoped>
.modal-enter-active,
.modal-leave-active {
  transition: opacity 0.25s cubic-bezier(0.32, 0.72, 0, 1);
}
.modal-enter-active > div,
.modal-leave-active > div {
  transition:
    transform 0.3s cubic-bezier(0.32, 0.72, 0, 1),
    opacity 0.25s cubic-bezier(0.32, 0.72, 0, 1);
}
.modal-enter-from,
.modal-leave-to {
  opacity: 0;
}
.modal-enter-from > div,
.modal-leave-to > div {
  transform: scale(0.98);
  opacity: 0;
}
</style>
