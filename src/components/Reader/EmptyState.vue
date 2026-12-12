<template>
  <div class="flex flex-col items-center justify-center h-full text-center px-8">
    <!-- Decorative icon -->
    <div class="w-20 h-20 rounded-[18px] bg-[var(--accent-soft)] flex items-center justify-center mb-6">
      <svg
        class="w-10 h-10 text-[var(--accent-text)]"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
      >
        <path d="M4 4h16v16H4V4z" stroke-dasharray="4 2" />
        <path d="M8 8h8M8 12h6M8 16h4" />
      </svg>
    </div>

    <h2 class="t-title-2 text-[var(--label)] mb-2">{{ t('app.name') }}</h2>
    <p class="t-footnote text-[var(--label-2)] max-w-xs leading-relaxed">
      {{ t('reader.no_content') }}
    </p>

    <div v-if="!explorerStore.rootPath" class="mt-6">
      <button class="btn btn--prominent" @click="explorerStore.chooseFolder()">
        {{ t('sidebar.open_folder') }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { useExplorerStore } from '@/stores/explorer';
import { useI18n } from '@/composables/useI18n';

const explorerStore = useExplorerStore();
const { t } = useI18n();
</script>
