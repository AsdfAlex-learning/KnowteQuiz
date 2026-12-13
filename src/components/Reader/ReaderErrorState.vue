<template>
  <div class="flex flex-col items-center justify-center h-full text-center px-8" data-testid="reader-error">
    <div class="w-20 h-20 rounded-[18px] bg-[var(--tint-error)] flex items-center justify-center mb-6">
      <svg
        class="w-10 h-10 text-[var(--color-error)]"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
      >
        <circle cx="12" cy="12" r="9" />
        <path d="M12 7.5v5m0 3.5h.01" stroke-linecap="round" />
      </svg>
    </div>

    <h2 class="t-title-3 text-[var(--label)] mb-2">{{ t('reader.load_failed') }}</h2>
    <p
      role="alert"
      class="t-footnote text-[var(--label-2)] max-w-md leading-relaxed break-words"
      data-testid="reader-error-message"
    >
      {{ message }}
    </p>

    <button class="btn btn--prominent mt-6" :disabled="busy" data-testid="reader-error-retry" @click="$emit('retry')">
      {{ busy ? t('common.loading') : t('common.retry') }}
    </button>
  </div>
</template>

<script setup lang="ts">
import { useI18n } from '@/composables/useI18n';

defineProps<{
  message: string;
  busy?: boolean;
}>();

defineEmits<{
  retry: [];
}>();

const { t } = useI18n();
</script>
