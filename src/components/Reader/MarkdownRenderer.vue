<template>
  <div class="flex-1 flex flex-col relative">
    <!-- Search bar -->
    <div
      v-if="showSearch"
      class="flex items-center gap-2 px-4 py-2 border-b border-[var(--separator)] bg-[var(--bg-2)]"
    >
      <input
        ref="searchInput"
        v-model="searchQuery"
        type="text"
        :placeholder="t('reader.find_in_note')"
        class="field field--search flex-1"
        @input="handleSearchInput"
        @keydown.enter.prevent="findNext"
        @keydown.escape="closeSearch"
      />
      <span class="t-caption-1 text-[var(--label-2)] min-w-[40px] text-center tabular-nums">{{ matchInfo }}</span>
      <button class="btn btn--icon" :title="t('reader.previous_match')" @click="findPrev">
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6">
          <path d="M3 7.5L6 4.5l3 3" />
        </svg>
      </button>
      <button class="btn btn--icon" :title="t('reader.next_match')" @click="findNext">
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6">
          <path d="M3 4.5l3 3 3-3" />
        </svg>
      </button>
      <button class="btn btn--icon" :title="t('reader.close_search')" @click="closeSearch">
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6">
          <path d="M3 3l6 6M9 3l-6 6" />
        </svg>
      </button>
    </div>

    <div class="flex-1 flex">
      <!-- TOC sidebar -->
      <aside
        v-if="showToc && tocHeadings.length > 0"
        class="w-52 shrink-0 overflow-y-auto border-r border-[var(--separator)] bg-[var(--bg-2)] px-3 py-4"
      >
        <div class="flex items-center justify-between mb-2">
          <span class="t-caption-1 font-semibold text-[var(--label-2)]">{{ t('reader.outline') }}</span>
          <button class="btn btn--icon" :aria-label="t('reader.outline')" @click="showToc = false">
            <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6">
              <path d="M3 3l6 6M9 3l-6 6" />
            </svg>
          </button>
        </div>
        <nav>
          <a
            v-for="h in tocHeadings"
            :key="h.id"
            class="block truncate rounded-[5px] px-1.5 py-1 text-[length:var(--text-caption-1)] leading-snug cursor-pointer transition-colors"
            :class="{
              'text-[var(--label-2)] hover:bg-[var(--fill-2)] hover:text-[var(--label)]': true,
              'pl-1.5 font-semibold text-[var(--label)]': h.level === 1,
              'pl-3.5': h.level === 2,
              'pl-5': h.level === 3,
              'pl-7': h.level >= 4,
            }"
            @click.prevent="scrollToHeading(h.id)"
          >
            {{ h.text }}
          </a>
        </nav>
      </aside>

      <!-- Main content -->
      <div class="flex-1 overflow-y-auto px-6 py-8">
        <!-- Loading state -->
        <LoadingSpinner v-if="readerStore.isLoading" :label="t('reader.loading')" overlay />

        <!-- Rendered markdown -->
        <article
          v-else-if="readerStore.currentNote"
          ref="articleRef"
          v-mermaid
          class="markdown-body max-w-[700px] mx-auto w-full"
          data-testid="note-content"
          v-html="renderedHtml"
        />

        <!-- Empty state -->
        <EmptyState v-else />
      </div>
    </div>

    <!-- TOC toggle button -->
    <button
      v-if="tocHeadings.length > 0 && !showToc"
      class="absolute right-4 bottom-4 w-9 h-9 rounded-full bg-[var(--bg-cell)] shadow-[var(--shadow-md)] text-[var(--accent-text)] flex items-center justify-center z-10"
      data-glass-panel="content"
      :title="t('reader.outline')"
      :aria-label="t('reader.outline')"
      @click="showToc = true"
    >
      <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5">
        <path d="M3 4.5h10M3 8h10M3 11.5h7" />
      </svg>
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { useReaderStore } from '@/stores/reader';
import { convertFileSrc, isTauri } from '@/services/tauri';
import { createMarkdownIt, renderMarkdownWithFallback, uniqueHeadingId } from '@/utils/markdown';
import { extractHeadings, type TocHeading } from '@/utils/markdown';
import { configureMarkdownAssetRenderer, markdownWebAssetUrl } from '@/utils/markdownAssets';
import { MERMAID_BLOCK_SELECTOR, renderMermaidIn } from '@/utils/mermaidRenderer';
import { vMermaid } from '@/directives/mermaidDirective';
import { useI18n } from '@/composables/useI18n';
import EmptyState from './EmptyState.vue';
import LoadingSpinner from '@/components/common/LoadingSpinner.vue';

const readerStore = useReaderStore();
const { t } = useI18n();

const md = createMarkdownIt({
  breaks: false,
  linkify: true,
  typographer: true,
  wrapHighlighted: true,
});
configureMarkdownAssetRenderer(
  md,
  () => readerStore.currentNote?.path,
  (path) => (isTauri() ? convertFileSrc(path) : markdownWebAssetUrl(path))
);

let renderHeadingCounts = new Map<string, number>();
md.renderer.rules.heading_open = function (tokens, idx) {
  const token = tokens[idx];
  const level = token.tag;
  const nextToken = tokens[idx + 1];
  const text = nextToken?.type === 'inline' ? nextToken.content || '' : '';
  const id = uniqueHeadingId(text, renderHeadingCounts);
  return `<${level} id="${id}">`;
};

const renderedHtml = computed(() => {
  if (!readerStore.currentNote?.content) return '';
  return renderMarkdownWithFallback(readerStore.currentNote.content, (source) => {
    renderHeadingCounts = new Map<string, number>();
    return md.render(source);
  });
});

// TOC outline
const showToc = ref(false);
const tocHeadings = computed<TocHeading[]>(() => {
  if (!readerStore.currentNote?.content) return [];
  return extractHeadings(readerStore.currentNote.content);
});

function scrollToHeading(id: string) {
  const el = document.getElementById(id);
  if (el) {
    el.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }
}

// In-note search: DOM-based highlighting over the rendered article. The raw
// HTML stays the source of truth; matches are <mark> nodes injected into the
// live DOM and removed by restoring the original innerHTML.
const showSearch = ref(false);
const searchQuery = ref('');
const searchInput = ref<HTMLInputElement | null>(null);
const articleRef = ref<HTMLElement | null>(null);
const matchInfo = ref('');
const searchMatches = ref<HTMLElement[]>([]);
const activeMatchIndex = ref(-1);
let searchTimer: ReturnType<typeof setTimeout> | null = null;

function handleSearchInput() {
  if (searchTimer) clearTimeout(searchTimer);
  searchTimer = setTimeout(() => {
    doSearch();
  }, 150);
}

function doSearch() {
  const query = searchQuery.value.trim().toLowerCase();
  if (!query) {
    clearFind();
    return;
  }
  const container = articleRef.value;
  if (!container) return;

  // Start from the pristine render so repeated searches never nest marks.
  container.innerHTML = renderedHtml.value;
  void renderMermaidIn(container);
  searchMatches.value = [];
  activeMatchIndex.value = -1;

  const walker = document.createTreeWalker(container, NodeFilter.SHOW_TEXT, {
    acceptNode(node: Node): number {
      const parent = (node as Text).parentElement;
      if (parent && (parent.tagName === 'SCRIPT' || parent.tagName === 'STYLE')) {
        return NodeFilter.FILTER_REJECT;
      }
      if (parent?.closest(MERMAID_BLOCK_SELECTOR)) {
        return NodeFilter.FILTER_REJECT;
      }
      return node.nodeValue && node.nodeValue.toLowerCase().includes(query)
        ? NodeFilter.FILTER_ACCEPT
        : NodeFilter.FILTER_REJECT;
    },
  });

  const textNodes: Text[] = [];
  let current = walker.nextNode();
  while (current) {
    textNodes.push(current as Text);
    current = walker.nextNode();
  }

  for (const node of textNodes) {
    const text = node.nodeValue ?? '';
    const lower = text.toLowerCase();
    const fragment = document.createDocumentFragment();
    let cursor = 0;
    let start = lower.indexOf(query);
    while (start >= 0) {
      if (start > cursor) {
        fragment.appendChild(document.createTextNode(text.slice(cursor, start)));
      }
      const mark = document.createElement('mark');
      mark.setAttribute('data-search-hit', '');
      mark.textContent = text.slice(start, start + query.length);
      fragment.appendChild(mark);
      searchMatches.value.push(mark);
      cursor = start + query.length;
      start = lower.indexOf(query, cursor);
    }
    if (cursor < text.length) {
      fragment.appendChild(document.createTextNode(text.slice(cursor)));
    }
    node.parentNode?.replaceChild(fragment, node);
  }

  if (searchMatches.value.length > 0) {
    setActiveMatch(0);
  } else {
    matchInfo.value = '0/0';
  }
}

function setActiveMatch(index: number) {
  searchMatches.value.forEach((mark, i) => {
    if (i === index) {
      mark.setAttribute('data-search-active', '');
    } else {
      mark.removeAttribute('data-search-active');
    }
  });
  activeMatchIndex.value = index;
  matchInfo.value = `${index + 1}/${searchMatches.value.length}`;
  // Optional call: jsdom test environments don't implement scrollIntoView.
  searchMatches.value[index]?.scrollIntoView?.({ behavior: 'smooth', block: 'center' });
}

function findNext() {
  if (searchMatches.value.length === 0) return;
  setActiveMatch((activeMatchIndex.value + 1) % searchMatches.value.length);
}

function findPrev() {
  if (searchMatches.value.length === 0) return;
  setActiveMatch((activeMatchIndex.value - 1 + searchMatches.value.length) % searchMatches.value.length);
}

function clearFind() {
  const container = articleRef.value;
  if (container) {
    container.innerHTML = renderedHtml.value;
    void renderMermaidIn(container);
  }
  searchMatches.value = [];
  activeMatchIndex.value = -1;
  matchInfo.value = '';
}

function closeSearch() {
  if (searchTimer) {
    clearTimeout(searchTimer);
    searchTimer = null;
  }
  showSearch.value = false;
  searchQuery.value = '';
  clearFind();
}

async function openSearch() {
  showSearch.value = true;
  await nextTick();
  searchInput.value?.focus();
  if (searchQuery.value) {
    doSearch();
  }
}

function handleKeydown(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key === 'f') {
    e.preventDefault();
    openSearch();
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeydown);
});

onUnmounted(() => {
  if (searchTimer) {
    clearTimeout(searchTimer);
    searchTimer = null;
  }
  window.removeEventListener('keydown', handleKeydown);
});

// Re-run the active search when the note content changes under it.
watch(renderedHtml, () => {
  if (!showSearch.value || !searchQuery.value.trim()) return;
  void nextTick(doSearch);
});
</script>

<style scoped>
:deep(mark[data-search-hit]) {
  background: var(--accent-soft);
  color: inherit;
  border-radius: 3px;
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 30%, transparent);
}

:deep(mark[data-search-active]) {
  background: var(--accent-fill);
  color: var(--accent-on);
  box-shadow: none;
}
</style>
