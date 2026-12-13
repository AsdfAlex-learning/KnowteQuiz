<template>
  <slot v-if="!message" />
  <div
    v-else
    class="h-screen w-screen flex flex-col items-center justify-center text-center px-8 bg-[var(--bg)]"
    data-testid="app-error-boundary"
  >
    <h2 class="t-title-3 text-[var(--label)] mb-2">{{ t('common.render_failed') }}</h2>
    <p
      role="alert"
      class="t-footnote text-[var(--label-2)] max-w-md leading-relaxed break-words"
      data-testid="app-error-message"
    >
      {{ message }}
    </p>
    <button class="btn btn--prominent mt-6" data-testid="app-error-retry" @click="message = null">
      {{ t('common.retry') }}
    </button>
  </div>
</template>

<script setup lang="ts">
import { onErrorCaptured, ref } from 'vue';
import { useI18n } from '@/composables/useI18n';

const { t } = useI18n();
const message = ref<string | null>(null);

// Without this a render error unmounts the whole tree and leaves a blank window.
onErrorCaptured((err) => {
  message.value = err instanceof Error ? err.message : String(err);
  return false;
});
</script>
