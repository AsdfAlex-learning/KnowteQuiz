<template>
  <Teleport to="body">
    <Transition name="modal">
      <div
        v-if="modelValue"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm"
        @mousedown.self="$emit('update:modelValue', false)"
      >
        <div
          ref="dialogRef"
          role="dialog"
          aria-modal="true"
          aria-labelledby="settings-modal-title"
          tabindex="-1"
          class="relative flex flex-col w-full max-w-2xl max-h-[85vh] bg-[var(--bg-base)] rounded-xl border border-[var(--border-default)] shadow-2xl focus:outline-none"
        >
          <!-- Header -->
          <div class="flex items-center justify-between px-6 py-4 border-b border-[var(--border-default)]">
            <h2 id="settings-modal-title" class="text-lg font-semibold text-[var(--text-primary)]">
              {{ t('settings_page.title') }}
            </h2>
            <button
              class="w-8 h-8 flex items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-[var(--bg-active)] hover:text-[var(--text-primary)] transition-colors"
              :aria-label="t('common.close')"
              @click="$emit('update:modelValue', false)"
            >
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M4 4l8 8M12 4l-8 8" />
              </svg>
            </button>
          </div>

          <!-- Body (scrollable) -->
          <div class="flex-1 overflow-y-auto px-6 py-4 space-y-6">
            <!-- Tab Navigation -->
            <div class="flex gap-1 p-1 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-default)]">
              <button
                v-for="tab in tabs"
                :key="tab.key"
                class="flex-1 py-1.5 px-3 rounded-md text-sm font-medium transition-colors"
                :class="
                  activeTab === tab.key
                    ? 'bg-[var(--accent-purple)] text-[var(--bg-base)]'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                "
                @click="activeTab = tab.key"
              >
                {{ tab.label }}
              </button>
            </div>

            <!-- General Tab -->
            <template v-if="activeTab === 'general'">
              <!-- Language settings -->
              <div class="space-y-3">
                <h3 class="text-sm font-medium text-[var(--text-primary)]">{{ t('settings_page.language') }}</h3>
                <div class="grid grid-cols-2 gap-3">
                  <div class="space-y-1">
                    <label class="text-xs text-[var(--text-muted)]">{{ t('settings_page.ui_language') }}</label>
                    <select
                      :value="localSettings.ui_language"
                      class="w-full px-3 py-2 text-sm bg-[var(--bg-elevated)] text-[var(--text-primary)] border border-[var(--border-default)] rounded-lg focus:border-[var(--border-focus)] focus:outline-none"
                      @change="handleLanguageChange"
                    >
                      <option v-for="loc in availableLocales" :key="loc.value" :value="loc.value">
                        {{ loc.label }}
                      </option>
                    </select>
                  </div>
                  <div class="space-y-1">
                    <label class="text-xs text-[var(--text-muted)]">{{ t('settings_page.quiz_language') }}</label>
                    <select
                      :value="localSettings.quiz.default_language"
                      class="w-full px-3 py-2 text-sm bg-[var(--bg-elevated)] text-[var(--text-primary)] border border-[var(--border-default)] rounded-lg focus:border-[var(--border-focus)] focus:outline-none"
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

              <div class="border-t border-[var(--border-default)]" />

              <!-- LLM Config -->
              <LLMConfigForm :llm="localSettings.llm" @update:llm="updateLLM" />

              <div class="border-t border-[var(--border-default)]" />

              <!-- Quiz Defaults -->
              <QuizDefaultsForm :model-value="localSettings.quiz" @update:model-value="updateQuiz" />

              <div class="border-t border-[var(--border-default)]" />
            </template>

            <!-- Appearance Tab -->
            <template v-if="activeTab === 'appearance'">
              <AppearanceSettings :model-value="localSettings.theme_config" @update:model-value="updateThemeConfig" />
            </template>

            <!-- Data Management -->
            <template v-if="activeTab === 'general'">
              <div class="space-y-3">
                <h3 class="text-sm font-medium text-[var(--text-primary)]">{{ t('settings_page.data_files') }}</h3>

                <div class="flex gap-2">
                  <button
                    class="flex-1 py-2 rounded-lg text-sm font-medium transition-colors btn-press"
                    :class="
                      testing
                        ? 'bg-[var(--bg-active)] text-[var(--text-muted)] cursor-wait'
                        : 'bg-[var(--accent-purple)] text-[var(--bg-base)] hover:bg-[var(--accent-lavender)]'
                    "
                    :disabled="testing"
                    @click="handleTestConnection"
                  >
                    {{ testing ? t('settings_page.testing') : t('settings_page.test_connection') }}
                  </button>

                  <button
                    class="flex-1 py-2 rounded-lg text-sm font-medium bg-[var(--bg-elevated)] text-[var(--text-primary)] hover:bg-[var(--bg-active)] transition-colors disabled:opacity-50"
                    :disabled="probing"
                    @click="handleProbeLlm"
                  >
                    {{ probing ? t('settings_page.probing') : t('settings_page.probe_llm') }}
                  </button>
                </div>

                <div
                  v-if="connectionResult !== null"
                  class="flex items-center gap-2 text-xs px-3 py-2 rounded-lg"
                  :class="
                    connectionResult.ok
                      ? 'bg-[var(--accent-green)]/10 text-[var(--accent-green)]'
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
                  class="rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] p-3 space-y-1"
                >
                  <p class="text-xs font-medium text-[var(--text-primary)]">
                    {{ t('settings_page.model') }}: {{ settingsStore.llmCapabilities.default_model }}
                  </p>
                  <p class="text-xs text-[var(--text-muted)]">
                    {{ t('settings_page.streaming') }}:
                    {{
                      settingsStore.llmCapabilities.supports_streaming
                        ? '✓ ' + t('common.confirm')
                        : '✗ ' + t('common.cancel')
                    }}
                  </p>
                  <p class="text-xs text-[var(--text-muted)]">
                    {{ t('settings_page.json_object') }}:
                    {{
                      settingsStore.llmCapabilities.supports_response_format
                        ? '✓ ' + t('common.confirm')
                        : '✗ ' + t('common.cancel')
                    }}
                  </p>
                  <p
                    v-if="settingsStore.llmCapabilities.available_models.length > 0"
                    class="text-xs text-[var(--text-muted)] mt-1"
                  >
                    {{ t('settings_page.available_models') }}:
                    {{ settingsStore.llmCapabilities.available_models.join(', ') }}
                  </p>
                </div>
                <div v-if="settingsStore.probeErr" class="text-xs text-[var(--color-error)]">
                  {{ settingsStore.probeErr }}
                </div>

                <div class="flex gap-2">
                  <button
                    class="flex-1 py-2 rounded-lg text-sm font-medium bg-[var(--bg-elevated)] text-[var(--text-primary)] hover:bg-[var(--bg-active)] transition-colors btn-press"
                    :disabled="backingUp"
                    @click="handleBackup"
                  >
                    {{ backingUp ? t('settings_page.backing_up') : t('settings_page.backup') }}
                  </button>
                  <button
                    class="flex-1 py-2 rounded-lg text-sm font-medium bg-[var(--bg-elevated)] text-[var(--text-primary)] hover:bg-[var(--bg-active)] transition-colors btn-press"
                    :disabled="restoring"
                    @click="handleRestore"
                  >
                    {{ restoring ? t('settings_page.restoring') : t('settings_page.restore') }}
                  </button>
                </div>

                <button
                  class="w-full py-2 rounded-lg text-sm font-medium bg-[var(--bg-elevated)] text-[var(--text-primary)] hover:bg-[var(--bg-active)] transition-colors btn-press"
                  :disabled="settingsStore.isCleaningUp"
                  @click="handleCleanupSessions"
                >
                  {{
                    settingsStore.isCleaningUp ? t('settings_page.cleaning_up') : t('settings_page.cleanup_sessions')
                  }}
                </button>

                <div
                  v-if="settingsStore.cleanupResult"
                  class="rounded-lg border border-[var(--accent-green)]/30 bg-[var(--accent-green)]/10 p-3"
                >
                  <p class="text-xs font-medium text-[var(--accent-green)]">
                    {{ t('settings_page.removed_sessions', { count: settingsStore.cleanupResult.deleted_count }) }}
                  </p>
                  <p class="mt-1 text-xs text-[var(--text-muted)]">
                    {{ t('settings_page.kept_sessions', { count: settingsStore.cleanupResult.remaining_count }) }}
                  </p>
                </div>

                <div v-if="settingsStore.cleanupErr" class="text-xs text-[var(--color-error)]">
                  {{ settingsStore.cleanupErr }}
                </div>

                <div
                  v-if="settingsStore.lastBackupResult"
                  class="rounded-lg border border-[var(--accent-green)]/30 bg-[var(--accent-green)]/10 p-3"
                >
                  <p class="text-xs font-medium text-[var(--accent-green)]">
                    {{ t('settings_page.backed_up_files', { count: settingsStore.lastBackupResult.files.length }) }}
                  </p>
                  <p class="mt-1 truncate text-xs text-[var(--text-muted)]">
                    {{ backupFolderName(settingsStore.lastBackupResult.backup_dir) }}
                  </p>
                </div>

                <div
                  v-if="settingsStore.lastRestoreResult"
                  class="rounded-lg border border-[var(--accent-green)]/30 bg-[var(--accent-green)]/10 p-3"
                >
                  <p class="text-xs font-medium text-[var(--accent-green)]">
                    {{ t('settings_page.restored_files', { count: settingsStore.lastRestoreResult.files.length }) }}
                  </p>
                  <p class="mt-1 truncate text-xs text-[var(--text-muted)]">
                    {{ backupFolderName(settingsStore.lastRestoreResult.backup_dir) }}
                  </p>
                </div>

                <!-- Data Files -->
                <div class="space-y-2 rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] p-3">
                  <div class="flex items-center justify-between gap-3">
                    <div class="min-w-0">
                      <p v-if="settingsStore.dataStatus" class="mt-1 truncate text-[11px] text-[var(--text-muted)]">
                        {{ settingsStore.dataStatus.data_dir }}
                      </p>
                    </div>
                    <div class="flex items-center gap-1">
                      <button
                        class="shrink-0 rounded-lg px-2 py-1 text-xs text-[var(--text-muted)] hover:bg-[var(--bg-active)]"
                        @click="handleOpenDataDir"
                      >
                        {{ t('settings_page.open_data_dir') }}
                      </button>
                      <button
                        class="shrink-0 rounded-lg px-2 py-1 text-xs text-[var(--text-muted)] hover:bg-[var(--bg-active)]"
                        @click="settingsStore.loadDataStatus()"
                      >
                        {{ t('settings_page.refresh') }}
                      </button>
                    </div>
                  </div>

                  <div v-if="settingsStore.dataStatus" class="space-y-1">
                    <div
                      v-for="file in settingsStore.dataStatus.files"
                      :key="file.name"
                      class="grid grid-cols-[minmax(0,1fr)_auto] gap-x-2 gap-y-0.5 text-xs"
                    >
                      <span class="truncate text-[var(--text-primary)]">{{ file.name }}</span>
                      <span :class="file.exists ? 'text-[var(--text-muted)]' : 'text-[var(--color-error)]'">
                        {{ file.exists ? formatFileSize(file.size_bytes) : t('common.missing') }}
                      </span>
                      <span
                        v-if="file.exists && file.modified_at"
                        class="col-span-2 truncate text-[11px] text-[var(--text-muted)]"
                      >
                        {{ formatModifiedAt(file.modified_at) }}
                      </span>
                    </div>
                  </div>

                  <p v-else-if="settingsStore.dataStatusError" class="text-xs text-[var(--color-error)]">
                    {{ settingsStore.dataStatusError }}
                  </p>
                  <p v-if="settingsStore.openDirErr" class="text-[11px] text-[var(--color-error)]">
                    {{ settingsStore.openDirErr }}
                  </p>
                </div>

                <div
                  v-if="settingsStore.error"
                  class="rounded-lg border border-[var(--color-error)]/40 bg-[var(--color-error)]/10 p-3"
                >
                  <p class="text-xs font-medium text-[var(--color-error)]">
                    {{ t('settings_page.settings_error') }}
                  </p>
                  <p class="mt-1 text-xs leading-relaxed text-[var(--text-muted)]">
                    {{ settingsStore.error }}
                  </p>
                  <button
                    class="mt-2 rounded-md border border-[var(--border-default)] px-2.5 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-50"
                    :disabled="settingsStore.loading"
                    @click="handleReloadSettings"
                  >
                    {{ t('settings_page.reload_settings') }}
                  </button>
                </div>
              </div>
            </template>
          </div>

          <!-- Footer -->
          <div class="flex items-center justify-end gap-3 px-6 py-4 border-t border-[var(--border-default)]">
            <button
              class="px-5 py-2.5 rounded-lg text-sm font-medium bg-[var(--bg-elevated)] text-[var(--text-primary)] hover:bg-[var(--bg-active)] transition-colors"
              @click="$emit('update:modelValue', false)"
            >
              {{ t('common.cancel') }}
            </button>
            <button
              class="px-5 py-2.5 rounded-lg text-sm font-medium transition-colors btn-press"
              :class="
                saving
                  ? 'bg-[var(--bg-active)] text-[var(--text-muted)] cursor-wait'
                  : 'bg-[var(--accent-purple)] text-[var(--bg-base)] hover:bg-[var(--accent-lavender)]'
              "
              :disabled="saving"
              @click="handleSaveAndQuit"
            >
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
import type { ConnectionTestResult, Settings, SettingsLLM, SettingsQuiz, ThemeConfig } from '@/types/settings';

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

// Sync when modal opens (immediate covers mount-while-open in tests)
watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      Object.assign(localSettings, JSON.parse(JSON.stringify(settingsStore.settings)));
      baselineSettings.value = JSON.parse(JSON.stringify(settingsStore.settings));
      void nextTick(focusFirstInDialog);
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
const connectionResult = ref<ConnectionTestResult | null>(null);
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
  transition: opacity 0.2s ease;
}
.modal-enter-active > div,
.modal-leave-active > div {
  transition:
    transform 0.2s ease,
    opacity 0.2s ease;
}
.modal-enter-from,
.modal-leave-to {
  opacity: 0;
}
.modal-enter-from > div,
.modal-leave-to > div {
  transform: scale(0.95);
  opacity: 0;
}
</style>
