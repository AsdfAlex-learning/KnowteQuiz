<template>
  <div class="h-full flex flex-col">
    <!-- Due summary -->
    <div
      v-if="dueCount > 0"
      class="px-3 py-1.5 t-caption-1 font-medium text-[var(--color-error)] bg-[var(--tint-error)] border-b border-[var(--separator)]"
    >
      {{ t(mistakeStore.hasMore ? 'mistakes.due_count_page' : 'mistakes.due_count', { count: dueCount }) }}
    </div>

    <!-- Filter bar -->
    <div class="px-3 py-2 border-b border-[var(--separator)] flex items-center gap-1.5">
      <button
        v-for="f in filters"
        :key="f.value"
        class="chip"
        :aria-pressed="activeFilter === f.value"
        @click="handleFilter(f.value)"
      >
        {{ f.label }}
      </button>
      <span class="ml-auto t-caption-2 text-[var(--label-3)]">
        {{ t('error_book.items_count', { count: mistakeStore.items.length }) }}
      </span>
      <div class="flex items-center gap-1">
        <button
          class="btn btn--plain btn--sm"
          :disabled="mistakeStore.isExporting || mistakeStore.items.length === 0"
          :title="t('error_book.export_json')"
          @click="handleExport('json')"
        >
          JSON
        </button>
        <button
          class="btn btn--plain btn--sm"
          :disabled="mistakeStore.isExporting || mistakeStore.items.length === 0"
          :title="t('error_book.export_markdown')"
          @click="handleExport('markdown')"
        >
          MD
        </button>
      </div>
      <div
        v-if="mistakeStore.exportError"
        role="alert"
        class="t-caption-2 text-[var(--color-error)]"
        :title="mistakeStore.exportError"
      >
        {{ t('common.error') }}
      </div>
    </div>

    <!-- Search bar -->
    <div class="px-3 pt-2 grid grid-cols-1 gap-2">
      <input
        v-model="searchQuery"
        type="text"
        :placeholder="t('error_book.search')"
        class="field field--search w-full"
        @input="handleSearch"
      />
      <input
        v-model="blindSpotQuery"
        type="text"
        :placeholder="t('error_book.filter_blind_spot_placeholder')"
        class="field field--search w-full"
        @input="handleBlindSpotFilter"
      />
    </div>

    <!-- Detail view -->
    <div v-if="selectedMistake" class="flex-1 overflow-y-auto p-3">
      <MistakeDetail :mistake="selectedMistake!" @back="selectedId = null" @open-note="handleOpenNote" />
    </div>

    <!-- List view -->
    <div v-else class="flex-1 overflow-y-auto p-2 space-y-1">
      <div
        v-if="mistakeStore.loading && mistakeStore.items.length === 0"
        class="flex items-center justify-center py-8 t-footnote text-[var(--label-3)]"
      >
        {{ t('common.loading') }}
      </div>
      <div
        v-else-if="mistakeStore.listError"
        class="flex flex-col items-center justify-center py-12 text-[var(--color-error)]"
      >
        <p class="t-footnote">{{ t('error_book.load_failed') }}</p>
        <p class="t-caption-1 mt-1">{{ mistakeStore.listError }}</p>
      </div>
      <div
        v-else-if="mistakeStore.items.length === 0"
        class="flex flex-col items-center justify-center py-12 text-[var(--label-3)]"
      >
        <p class="t-footnote">{{ t('error_book.no_mistakes') }}</p>
        <p class="t-caption-1 mt-1">{{ t('error_book.empty_hint') }}</p>
      </div>
      <MistakeItem
        v-for="m in mistakeStore.items"
        :key="m.id"
        :mistake="m"
        :active="selectedId === m.id"
        @select="selectedId = m.id"
      />
      <button
        v-if="mistakeStore.hasMore"
        class="btn btn--plain btn--block"
        :disabled="mistakeStore.loading"
        @click="mistakeStore.loadNextPage()"
      >
        {{ mistakeStore.loading ? t('common.loading') : t('error_book.load_more') }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { useMistakeStore } from '@/stores/mistakes';
import { useNavigationStore } from '@/stores/navigation';
import { useI18n } from '@/composables/useI18n';
import { isDueOnOrBefore } from '@/utils/date';
import MistakeItem from './MistakeItem.vue';
import MistakeDetail from './MistakeDetail.vue';
import type { MistakeMode } from '@/types/mistake';

type FilterValue = 'all' | 'basic' | 'advanced' | 'due';

const { t } = useI18n();

const filters = computed<{ value: FilterValue; label: string }[]>(() => [
  { value: 'all', label: t('error_book.filter_all') },
  { value: 'basic', label: t('error_book.filter_basic') },
  { value: 'advanced', label: t('error_book.filter_advanced') },
  { value: 'due', label: t('mistakes.due') },
]);

const selectedId = ref<string | null>(null);
const searchQuery = ref('');
const blindSpotQuery = ref('');
const mistakeStore = useMistakeStore();
const navigationStore = useNavigationStore();

const activeFilter = computed<FilterValue>(() => {
  if (mistakeStore.dueFilter) return 'due';
  return mistakeStore.modeFilter ?? 'all';
});

const dueCount = computed(() => {
  return mistakeStore.items.filter((m) => (m.next_review_date ? isDueOnOrBefore(m.next_review_date) : false)).length;
});

const selectedMistake = computed(() => (selectedId.value ? (mistakeStore.entryById(selectedId.value) ?? null) : null));

async function handleFilter(value: FilterValue) {
  selectedId.value = null;
  if (value === 'due') {
    await mistakeStore.setModeFilter(undefined);
    await mistakeStore.setDueFilter(true);
  } else {
    await mistakeStore.setDueFilter(undefined);
    await mistakeStore.setModeFilter(value === 'all' ? undefined : (value as MistakeMode));
  }
}

function handleOpenNote(path: string) {
  navigationStore.openNote(path);
}

async function handleExport(format: 'json' | 'markdown') {
  await mistakeStore.exportMistakes(format);
}

let searchTimer: ReturnType<typeof setTimeout> | null = null;
let blindSpotTimer: ReturnType<typeof setTimeout> | null = null;

function handleSearch() {
  if (searchTimer) clearTimeout(searchTimer);
  searchTimer = setTimeout(async () => {
    selectedId.value = null;
    await mistakeStore.setSearchText(searchQuery.value);
  }, 250);
}

function handleBlindSpotFilter() {
  if (blindSpotTimer) clearTimeout(blindSpotTimer);
  blindSpotTimer = setTimeout(async () => {
    selectedId.value = null;
    await mistakeStore.setBlindSpotTag(blindSpotQuery.value);
  }, 250);
}

onMounted(async () => {
  await mistakeStore.loadPage();
});

onUnmounted(() => {
  if (searchTimer) clearTimeout(searchTimer);
  if (blindSpotTimer) clearTimeout(blindSpotTimer);
});
</script>
