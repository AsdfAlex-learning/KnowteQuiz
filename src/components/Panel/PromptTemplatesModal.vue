<template>
  <Teleport to="body">
    <Transition name="modal">
      <div
        v-if="modelValue"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/30"
        data-testid="prompt-templates-modal"
        @mousedown.self="close"
      >
        <div
          ref="dialogRef"
          role="dialog"
          aria-modal="true"
          aria-labelledby="prompt-templates-modal-title"
          tabindex="-1"
          class="relative flex flex-col w-full max-w-3xl max-h-[85vh] bg-[var(--bg-cell)] rounded-[var(--radius-sheet)] border border-[var(--separator)] shadow-[var(--shadow-lg)] focus:outline-none overflow-hidden"
        >
          <!-- Header -->
          <div class="flex items-center justify-between px-5 py-3 border-b border-[var(--separator)]">
            <h2 id="prompt-templates-modal-title" class="t-title-3 text-[var(--label)]">
              {{ t('prompt_templates.title') }}
            </h2>
            <button class="btn btn--icon" :aria-label="t('common.close')" data-testid="template-close" @click="close">
              <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8">
                <path d="M4 4l8 8M12 4l-8 8" />
              </svg>
            </button>
          </div>

          <!-- Body -->
          <div class="flex-1 flex min-h-0">
            <!-- Set list -->
            <aside class="w-52 shrink-0 border-r border-[var(--separator)] overflow-y-auto p-3 space-y-1">
              <p class="t-caption-2 text-[var(--label-3)] px-1 pb-1">{{ t('prompt_templates.sets') }}</p>
              <button
                v-for="set in store.sets"
                :key="set.name"
                class="w-full text-left rounded-[var(--radius-md)] px-2.5 py-2"
                :class="
                  selectedName === set.name && !isNewSet
                    ? 'bg-[var(--accent-blue)]/12 text-[var(--accent-text)]'
                    : 'text-[var(--label)] hover:bg-[var(--fill-2)]'
                "
                data-testid="template-set-item"
                @click="selectSet(set)"
              >
                <span class="t-caption-1 font-medium block truncate">{{ set.label }}</span>
                <span class="flex items-center gap-1 mt-0.5">
                  <span class="badge" :class="set.builtin ? 'badge--info' : 'badge--success'">
                    {{ set.builtin ? t('prompt_templates.builtin') : t('prompt_templates.custom') }}
                  </span>
                  <span v-if="set.builtin && set.customized" class="badge badge--warning">
                    {{ t('prompt_templates.modified') }}
                  </span>
                </span>
              </button>
              <button class="btn btn--secondary btn--sm w-full mt-2" data-testid="template-new" @click="startNew">
                + {{ t('prompt_templates.new_set') }}
              </button>
              <p v-if="store.error" role="alert" class="t-caption-2 text-[var(--color-error)] px-1 pt-2">
                {{ t('prompt_templates.load_failed') }}
              </p>
            </aside>

            <!-- Editor -->
            <div class="flex-1 min-w-0 flex flex-col">
              <div v-if="draft" class="flex-1 overflow-y-auto px-5 py-4 space-y-4">
                <div class="grid grid-cols-2 gap-3">
                  <label class="block">
                    <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('prompt_templates.name') }}</span>
                    <input
                      v-model="draft.name"
                      class="field w-full"
                      data-testid="template-name"
                      :disabled="!isNewSet"
                    />
                    <span class="t-caption-2 text-[var(--label-3)] mt-1 block">{{
                      t('prompt_templates.name_hint')
                    }}</span>
                  </label>
                  <label class="block">
                    <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('prompt_templates.label') }}</span>
                    <input v-model="draft.label" class="field w-full" data-testid="template-label" />
                  </label>
                </div>

                <label class="block">
                  <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{
                    t('prompt_templates.description')
                  }}</span>
                  <input v-model="draft.description" class="field w-full" data-testid="template-description" />
                </label>

                <div v-for="kind in PROMPT_TEMPLATE_KINDS" :key="kind" class="space-y-1">
                  <label class="block">
                    <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{
                      t(`prompt_templates.${kind}`)
                    }}</span>
                    <textarea
                      v-model="draft[kind]"
                      class="field w-full font-mono"
                      rows="8"
                      :data-testid="`template-editor-${kind}`"
                    />
                  </label>
                  <div class="flex flex-wrap items-center gap-1">
                    <span class="t-caption-2 text-[var(--label-3)]">{{ t('prompt_templates.vars_hint') }}:</span>
                    <code
                      v-for="variable in PROMPT_TEMPLATE_VARS[kind]"
                      :key="variable"
                      class="t-caption-2 px-1.5 py-0.5 rounded-[var(--radius-sm)] bg-[var(--fill-2)] text-[var(--label-2)]"
                    >
                      {{ placeholder(variable) }}
                    </code>
                  </div>
                </div>
              </div>
              <div v-else class="flex-1 flex items-center justify-center px-5">
                <p class="t-caption-1 text-[var(--label-3)]">{{ t('prompt_templates.select_hint') }}</p>
              </div>

              <!-- Footer -->
              <div
                class="flex items-center justify-between gap-2 px-5 py-3 border-t border-[var(--separator)] bg-[var(--bg-cell)]"
              >
                <div>
                  <button
                    v-if="draft && !draft.builtin"
                    class="btn btn--plain text-[var(--color-error)]"
                    data-testid="template-delete"
                    @click="handleDelete"
                  >
                    {{ t('prompt_templates.delete') }}
                  </button>
                  <button
                    v-else-if="draft && draft.customized"
                    class="btn btn--plain"
                    data-testid="template-reset"
                    @click="handleReset"
                  >
                    {{ t('prompt_templates.reset') }}
                  </button>
                </div>
                <div class="flex items-center gap-2">
                  <button class="btn btn--plain" @click="close">{{ t('common.cancel') }}</button>
                  <button
                    class="btn btn--prominent"
                    :disabled="saving || !draft"
                    data-testid="template-save"
                    @click="handleSave"
                  >
                    {{ saving ? t('prompt_templates.saving') : t('prompt_templates.save') }}
                  </button>
                </div>
              </div>
            </div>
          </div>

          <p v-if="actionError" role="alert" class="px-5 pb-3 t-caption-1 text-[var(--color-error)]">
            {{ actionError }}
          </p>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, watch, onMounted, onUnmounted, nextTick } from 'vue';
import { usePromptTemplatesStore } from '@/stores/promptTemplates';
import { useI18n } from '@/composables/useI18n';
import { PROMPT_TEMPLATE_KINDS, PROMPT_TEMPLATE_VARS, type PromptTemplateSet } from '@/types/promptTemplates';

const props = defineProps<{
  modelValue: boolean;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
}>();

const store = usePromptTemplatesStore();
const { t } = useI18n();

const selectedName = ref<string | null>(null);
const isNewSet = ref(false);
const draft = ref<PromptTemplateSet | null>(null);
const saving = ref(false);
const actionError = ref<string | null>(null);

function cloneSet(set: PromptTemplateSet): PromptTemplateSet {
  return JSON.parse(JSON.stringify(set)) as PromptTemplateSet;
}

/** `{{name}}` — kept out of the template because nested braces confuse the
 * template expression parser. */
function placeholder(variable: string): string {
  return '{{' + variable + '}}';
}

function selectSet(set: PromptTemplateSet) {
  selectedName.value = set.name;
  isNewSet.value = false;
  draft.value = cloneSet(set);
  actionError.value = null;
}

function startNew() {
  const base = store.sets.find((set) => set.name === 'default') ?? store.sets[0];
  draft.value = {
    name: '',
    label: '',
    description: '',
    quiz_template: base?.quiz_template ?? '',
    diagnosis_initial_template: base?.diagnosis_initial_template ?? '',
    diagnosis_followup_template: base?.diagnosis_followup_template ?? '',
    diagnosis_report_template: base?.diagnosis_report_template ?? '',
    builtin: false,
    customized: false,
  };
  selectedName.value = null;
  isNewSet.value = true;
  actionError.value = null;
}

function validate(): string | null {
  const current = draft.value;
  if (!current) return null;
  const name = current.name.trim();
  if (!name) return t('prompt_templates.error_name_required');
  if (isNewSet.value && store.sets.some((set) => set.name === name)) {
    return t('prompt_templates.error_name_taken');
  }
  return null;
}

async function handleSave() {
  const current = draft.value;
  if (!current) return;
  const validationError = validate();
  if (validationError) {
    actionError.value = validationError;
    return;
  }
  saving.value = true;
  actionError.value = null;
  try {
    const name = current.name.trim();
    await store.saveSet({ ...current, name });
    isNewSet.value = false;
    selectedName.value = name;
    const saved = store.sets.find((set) => set.name === name);
    if (saved) draft.value = cloneSet(saved);
  } catch (e) {
    actionError.value = e instanceof Error ? e.message : String(e);
  } finally {
    saving.value = false;
  }
}

async function handleDelete() {
  const current = draft.value;
  if (!current || current.builtin) return;
  if (!window.confirm(t('prompt_templates.confirm_delete'))) return;
  await removeByName(current.name);
}

async function handleReset() {
  const current = draft.value;
  if (!current || !current.builtin || !current.customized) return;
  if (!window.confirm(t('prompt_templates.confirm_reset'))) return;
  await removeByName(current.name);
}

/** Delete (custom set) and reset (built-in override) are the same backend
 * operation: drop the stored entry. The built-in then reappears pristine. */
async function removeByName(name: string) {
  saving.value = true;
  actionError.value = null;
  try {
    await store.removeSet(name);
    const fallback = store.sets.find((set) => set.name === name) ?? store.sets[0];
    if (fallback) {
      selectSet(fallback);
    } else {
      draft.value = null;
      selectedName.value = null;
    }
  } catch (e) {
    actionError.value = e instanceof Error ? e.message : String(e);
  } finally {
    saving.value = false;
  }
}

function close() {
  emit('update:modelValue', false);
}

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

/** Capture phase: this dialog stacks on top of the settings dialog, whose
 * window-level keydown handler must not see Escape/Tab while we are open. */
function handleDialogKeydown(e: KeyboardEvent) {
  if (!props.modelValue) return;
  if (e.key === 'Escape') {
    e.preventDefault();
    e.stopImmediatePropagation();
    close();
  } else if (e.key === 'Tab') {
    e.stopImmediatePropagation();
    trapTabFocus(e);
  }
}

const previouslyFocused = ref<HTMLElement | null>(null);

watch(
  () => props.modelValue,
  async (open) => {
    if (open) {
      previouslyFocused.value = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      actionError.value = null;
      if (!store.loaded) await store.loadSets();
      const current = selectedName.value ? store.sets.find((set) => set.name === selectedName.value) : undefined;
      if (current && !isNewSet.value) {
        selectSet(current);
      } else if (!isNewSet.value) {
        const first = store.sets[0];
        if (first) selectSet(first);
      }
      void nextTick(focusFirstInDialog);
    } else if (previouslyFocused.value) {
      previouslyFocused.value.focus();
      previouslyFocused.value = null;
    }
  },
  { immediate: true }
);

onMounted(() => {
  window.addEventListener('keydown', handleDialogKeydown, true);
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleDialogKeydown, true);
});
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
