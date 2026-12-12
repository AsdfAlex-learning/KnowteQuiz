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
  const savingIds = ref(new Set<string>());
  const savedIds = ref(new Set<string>());
  const errors = ref(new Map<string, string>());
  const reviewingIds = ref(new Set<string>());
  const reviewErrors = ref(new Map<string, string>());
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
        errors.value.set(key, 'Mistake was not saved');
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
      items.value = offset === 0 ? page : [...items.value, ...page];
      hasMore.value = page.length === PAGE_SIZE;
    } catch (e) {
      if (!isLatestListRequest(requestId)) return;
      listError.value = e instanceof Error ? e.message : String(e);
    } finally {
      finishListRequest(requestId);
    }
  }

  async function loadNextPage(): Promise<void> {
    if (loading.value || !hasMore.value) return;
    await loadPage(items.value.length);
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
        reviewErrors.value.set(mistakeId, 'Mistake was not marked reviewed');
        return false;
      }

      const reviewedAt = new Date().toISOString();
      items.value = items.value
        .map((item) => {
          if (item.id !== mistakeId) return item;
          const sm2 = sm2Update(item.ease_factor, item.interval_days, quality);
          return {
            ...item,
            review_count: item.review_count + 1,
            last_reviewed_at: reviewedAt,
            ease_factor: sm2.easeFactor,
            interval_days: sm2.intervalDays,
            next_review_date: sm2.nextReviewDate,
          };
        })
        // A reviewed entry moves its next review date out, so it can leave the
        // active (due) list without waiting for the next reload.
        .filter((item) => item.id !== mistakeId || matchesActiveFilters(item));
      return true;
    } catch (e) {
      reviewErrors.value.set(mistakeId, e instanceof Error ? e.message : String(e));
      return false;
    } finally {
      reviewingIds.value.delete(mistakeId);
    }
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
