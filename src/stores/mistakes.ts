import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
  exportMistakes as exportMistakesService,
  loadMistakes,
  markMistakeReviewed,
  saveMistake,
} from '../services/mistake';
import { sm2Update } from '../utils/sm2';
import { isDueOnOrBefore } from '../utils/date';
import { translate } from '../utils/i18n';
import type { MistakeEntry, MistakeMode } from '../types/mistake';

const PAGE_SIZE = 20;

export const useMistakeStore = defineStore('mistakes', () => {
  const items = ref<MistakeEntry[]>([]);
  const loading = ref(false);
  const listError = ref<string | null>(null);
  const modeFilter = ref<MistakeMode | undefined>(undefined);
  const searchText = ref<string | undefined>(undefined);
  const blindSpotTag = ref<string | undefined>(undefined);
  const dueFilter = ref<boolean | undefined>(undefined);
  const hasMore = ref(false);
  // Server-side cursor for the next page. Deriving it from `items.length` would
  // skip or repeat rows when a save or review removes one mid-pagination.
  const nextOffset = ref(0);
  const savingIds = ref(new Set<string>());
  const savedIds = ref(new Set<string>());
  const errors = ref(new Map<string, string>());
  const reviewingIds = ref(new Set<string>());
  const reviewErrors = ref(new Map<string, string>());
  // Entries a review pushed out of the active list stay resolvable so an open
  // detail view keeps working after its row leaves `items`.
  const reviewedOut = ref(new Map<string, MistakeEntry>());
  let listRequestId = 0;

  function isSaving(key: string): boolean {
    return savingIds.value.has(key);
  }

  function isSaved(key: string): boolean {
    return savedIds.value.has(key);
  }

  function errorFor(key: string): string | null {
    return errors.value.get(key) ?? null;
  }

  function isReviewing(id: string): boolean {
    return reviewingIds.value.has(id);
  }

  function reviewErrorFor(id: string): string | null {
    return reviewErrors.value.get(id) ?? null;
  }

  function clearSaveState(): void {
    savingIds.value = new Set();
    savedIds.value = new Set();
    errors.value = new Map();
  }

  async function saveEntry(key: string, entry: MistakeEntry): Promise<boolean> {
    if (isSaving(key) || isSaved(key)) return false;

    savingIds.value.add(key);
    errors.value.delete(key);
    try {
      const saved = await saveMistake(entry);
      if (!saved?.id) {
        errors.value.set(key, translate('mistakes.not_saved', 'Mistake was not saved'));
        return false;
      }
      savedIds.value.add(key);
      // The backend merges a duplicate by note + normalized question + mode and
      // returns the stable existing id, so drop both the new id and any row
      // with the same natural key before prepending the merged entry.
      const itemsWithoutEntry = items.value.filter((item) => item.id !== saved.id && !sameMistake(item, saved));
      if (matchesActiveFilters(saved)) {
        items.value = [saved, ...itemsWithoutEntry];
      } else {
        items.value = itemsWithoutEntry;
      }
      return true;
    } catch (e) {
      errors.value.set(key, e instanceof Error ? e.message : String(e));
      return false;
    } finally {
      savingIds.value.delete(key);
    }
  }

  function sameMistake(a: MistakeEntry, b: MistakeEntry): boolean {
    return (
      a.note_path === b.note_path &&
      a.mode === b.mode &&
      normalizeMistakeQuestion(a.question) === normalizeMistakeQuestion(b.question)
    );
  }

  function normalizeMistakeQuestion(question: string): string {
    return question.trim().replace(/\s+/g, ' ');
  }

  async function loadPage(offset = 0): Promise<void> {
    const requestId = nextListRequest();
    loading.value = true;
    listError.value = null;
    try {
      const page = await loadMistakes({
        mode: modeFilter.value,
        search_text: searchText.value,
        blind_spot_tag: blindSpotTag.value,
        due_only: dueFilter.value,
        offset,
        limit: PAGE_SIZE,
      });
      if (!isLatestListRequest(requestId)) return;
      if (offset === 0) {
        reviewedOut.value = new Map();
      }
      items.value = offset === 0 ? page : [...items.value, ...page];
      hasMore.value = page.length === PAGE_SIZE;
      nextOffset.value = offset + page.length;
    } catch (e) {
      if (!isLatestListRequest(requestId)) return;
      listError.value = e instanceof Error ? e.message : String(e);
    } finally {
      finishListRequest(requestId);
    }
  }

  async function loadNextPage(): Promise<void> {
    if (loading.value || !hasMore.value) return;
    await loadPage(nextOffset.value);
  }

  async function setModeFilter(mode: MistakeMode | undefined): Promise<void> {
    modeFilter.value = mode;
    await loadPage(0);
  }

  async function setSearchText(text: string): Promise<void> {
    searchText.value = text.trim() || undefined;
    await loadPage(0);
  }

  async function setBlindSpotTag(tag: string): Promise<void> {
    blindSpotTag.value = tag.trim() || undefined;
    await loadPage(0);
  }

  async function setDueFilter(due: boolean | undefined): Promise<void> {
    dueFilter.value = due;
    await loadPage(0);
  }

  async function markReviewed(mistakeId: string, quality: number): Promise<boolean> {
    if (isReviewing(mistakeId)) return false;

    reviewingIds.value.add(mistakeId);
    reviewErrors.value.delete(mistakeId);
    try {
      const reviewed = await markMistakeReviewed(mistakeId, quality);
      if (!reviewed) {
        reviewErrors.value.set(mistakeId, translate('mistakes.not_reviewed', 'Mistake was not marked reviewed'));
        return false;
      }

      const base = items.value.find((item) => item.id === mistakeId) ?? reviewedOut.value.get(mistakeId);
      if (!base) return true;

      const sm2 = sm2Update(base.ease_factor, base.interval_days, quality);
      const updated: MistakeEntry = {
        ...base,
        review_count: base.review_count + 1,
        last_reviewed_at: new Date().toISOString(),
        ease_factor: sm2.easeFactor,
        interval_days: sm2.intervalDays,
        next_review_date: sm2.nextReviewDate,
      };

      const next = new Map(reviewedOut.value);
      if (matchesActiveFilters(updated)) {
        next.delete(mistakeId);
        items.value = items.value.map((item) => (item.id === mistakeId ? updated : item));
      } else {
        // A reviewed entry moves its next review date out, so it can leave the
        // active (due) list without waiting for the next reload.
        next.set(mistakeId, updated);
        items.value = items.value.filter((item) => item.id !== mistakeId);
      }
      reviewedOut.value = next;
      return true;
    } catch (e) {
      reviewErrors.value.set(mistakeId, e instanceof Error ? e.message : String(e));
      return false;
    } finally {
      reviewingIds.value.delete(mistakeId);
    }
  }

  function entryById(mistakeId: string): MistakeEntry | undefined {
    return items.value.find((item) => item.id === mistakeId) ?? reviewedOut.value.get(mistakeId);
  }

  const exportError = ref<string | null>(null);
  const isExporting = ref(false);

  async function exportMistakes(format: 'json' | 'markdown'): Promise<boolean> {
    isExporting.value = true;
    exportError.value = null;
    try {
      await exportMistakesService(format);
      return true;
    } catch (e) {
      exportError.value = e instanceof Error ? e.message : String(e);
      return false;
    } finally {
      isExporting.value = false;
    }
  }

  function nextListRequest(): number {
    listRequestId += 1;
    return listRequestId;
  }

  function isLatestListRequest(requestId: number): boolean {
    return requestId === listRequestId;
  }

  function finishListRequest(requestId: number): void {
    if (isLatestListRequest(requestId)) {
      loading.value = false;
    }
  }

  function matchesActiveFilters(entry: MistakeEntry): boolean {
    if (modeFilter.value && entry.mode !== modeFilter.value) return false;

    const search = searchText.value?.toLowerCase();
    if (search && !searchableText(entry).includes(search)) return false;

    const tag = blindSpotTag.value?.toLowerCase();
    if (tag && !blindSpotTags(entry).some((value) => value.includes(tag))) return false;

    if (dueFilter.value && !(entry.next_review_date && isDueOnOrBefore(entry.next_review_date))) return false;

    return true;
  }

  function searchableText(entry: MistakeEntry): string {
    return [entry.question, entry.user_answer, entry.correct_answer, entry.explanation, entry.note_title]
      .join('\n')
      .toLowerCase();
  }

  function blindSpotTags(entry: MistakeEntry): string[] {
    return entry.diagnosis?.final_report.blind_spots.map((spot) => spot.tag.toLowerCase()) ?? [];
  }

  return {
    items,
    loading,
    listError,
    modeFilter,
    hasMore,
    savingIds,
    savedIds,
    reviewingIds,
    errors,
    reviewErrors,
    isSaving,
    isSaved,
    errorFor,
    isReviewing,
    reviewErrorFor,
    entryById,
    clearSaveState,
    saveEntry,
    loadPage,
    loadNextPage,
    setModeFilter,
    setSearchText,
    setBlindSpotTag,
    setDueFilter,
    markReviewed,
    searchText,
    blindSpotTag,
    dueFilter,
    exportMistakes,
    isExporting,
    exportError,
  };
});
