<template>
  <Teleport to="body">
    <div
      v-if="state.open"
      class="fixed inset-0 z-[100] flex items-center justify-center bg-black/50 p-4"
      role="dialog"
      aria-modal="true"
      :aria-label="t('folder_picker.title')"
      @click.self="cancel"
    >
      <div
        ref="dialogRef"
        tabindex="-1"
        class="w-full max-w-lg max-h-[75vh] flex flex-col rounded-[var(--radius-sheet)] bg-[var(--bg-cell)] shadow-[var(--shadow-lg)] overflow-hidden"
      >
        <header class="px-4 py-3 border-b border-[var(--separator)] flex items-center justify-between gap-3">
          <h2 class="text-[length:var(--text-footnote)] font-semibold text-[var(--label)]">
            {{ t('folder_picker.title') }}
          </h2>
          <button
            class="icon-btn"
            :title="t('folder_picker.cancel')"
            :aria-label="t('folder_picker.cancel')"
            @click="cancel"
          >
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6">
              <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" />
            </svg>
          </button>
        </header>

        <div class="px-3 py-2 border-b border-[var(--separator)] flex items-center gap-2">
          <button
            class="chip shrink-0"
            :disabled="!listing?.parent"
            :title="t('folder_picker.up')"
            @click="load(listing?.parent ?? undefined)"
          >
            ↑ {{ t('folder_picker.up') }}
          </button>
          <p class="min-w-0 truncate text-[11px] font-mono text-[var(--label-2)]">
            {{ listing?.path ?? '' }}
          </p>
        </div>

        <div class="flex-1 overflow-auto px-2 py-2">
          <div v-if="roots.length" class="flex flex-wrap gap-1.5 px-1 pb-2">
            <button v-for="root in roots" :key="root.path" class="chip" :title="root.path" @click="load(root.path)">
              {{ root.name }}
            </button>
          </div>

          <button
            v-for="directory in listing?.directories ?? []"
            :key="directory.path"
            class="dir-row"
            :title="directory.path"
            @click="load(directory.path)"
          >
            <svg class="w-4 h-4 shrink-0 text-[var(--accent-text)]" viewBox="0 0 16 16" fill="currentColor">
              <path
                d="M1 3.5A1.5 1.5 0 012.5 2h3.172a1.5 1.5 0 011.06.44l.708.707a.5.5 0 00.353.146H13.5A1.5 1.5 0 0115 4.793v7.707a1.5 1.5 0 01-1.5 1.5h-11A1.5 1.5 0 011 12.5v-9z"
              />
            </svg>
            <span class="truncate">{{ directory.name }}</span>
          </button>

          <p v-if="loading" class="px-2 py-6 text-center text-[length:var(--text-xs)] text-[var(--label-2)]">
            {{ t('folder_picker.loading') }}
          </p>
          <p
            v-else-if="listing && listing.directories.length === 0"
            class="px-2 py-6 text-center text-[length:var(--text-xs)] text-[var(--label-3)]"
          >
            {{ t('folder_picker.empty') }}
          </p>
          <p v-if="error" role="alert" class="px-2 py-2 text-[length:var(--text-xs)] text-[var(--color-error)]">
            {{ error }}
          </p>
        </div>

        <footer class="px-4 py-3 border-t border-[var(--separator)] flex items-center justify-end gap-2">
          <button class="btn btn--secondary" @click="cancel">{{ t('folder_picker.cancel') }}</button>
          <button class="btn btn--prominent" :disabled="!listing || loading" @click="select">
            {{ t('folder_picker.select') }}
          </button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { listDirectories } from '@/services/note';
import { closeFolderPicker, folderPickerState } from '@/composables/useFolderPicker';
import { useI18n } from '@/composables/useI18n';
import type { DirectoryEntry, DirectoryListing } from '@/types/note';

const { t } = useI18n();
const state = folderPickerState();
const listing = ref<DirectoryListing | null>(null);
const roots = ref<DirectoryEntry[]>([]);
const loading = ref(false);
const error = ref<string | null>(null);

watch(
  () => state.open,
  (open) => {
    if (open) {
      listing.value = null;
      error.value = null;
      void load(state.startPath ?? undefined);
      void nextTick(() => dialogRef.value?.focus());
    }
  },
  { immediate: true }
);

async function load(path?: string) {
  loading.value = true;
  error.value = null;
  try {
    const next = await listDirectories(path);
    listing.value = next;
    roots.value = next.roots;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

function cancel() {
  closeFolderPicker(null);
}

function select() {
  if (listing.value) closeFolderPicker(listing.value.path);
}

const dialogRef = ref<HTMLElement | null>(null);
const FOCUSABLE = 'button:not([disabled]), [href], input, select, textarea, [tabindex]:not([tabindex="-1"])';

function onKeydown(event: KeyboardEvent) {
  if (!state.open) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    cancel();
    return;
  }
  if (event.key !== 'Tab') return;
  const dialog = dialogRef.value;
  if (!dialog) return;
  const focusables = Array.from(dialog.querySelectorAll<HTMLElement>(FOCUSABLE));
  if (focusables.length === 0) return;
  const first = focusables[0];
  const last = focusables[focusables.length - 1];
  const active = document.activeElement;
  const inside = active instanceof Node && dialog.contains(active);
  if (event.shiftKey && (active === first || !inside)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && (active === last || !inside)) {
    event.preventDefault();
    first.focus();
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown));
onUnmounted(() => window.removeEventListener('keydown', onKeydown));
</script>

<style scoped>
.icon-btn {
  width: 24px;
  height: 24px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-sm);
  color: var(--label-2);
}

.icon-btn:hover {
  background: var(--fill-2);
  color: var(--label);
}

.dir-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  min-height: 30px;
  padding: 0 8px;
  border-radius: var(--radius-sm);
  color: var(--label);
  font-size: var(--text-footnote);
  text-align: left;
}

.dir-row:hover {
  background: var(--fill-2);
}
</style>
