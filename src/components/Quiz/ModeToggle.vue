<template>
  <div class="segmented min-w-0">
    <button
      v-for="opt in options"
      :key="opt.value"
      class="flex-1 min-w-0 whitespace-nowrap overflow-hidden text-ellipsis"
      :aria-pressed="modelValue === opt.value"
      @click="$emit('update:modelValue', opt.value)"
    >
      {{ opt.label }}
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from '@/composables/useI18n';

export type QuizMode = 'basic' | 'advanced';

defineProps<{
  modelValue: QuizMode;
}>();

defineEmits<{
  'update:modelValue': [value: QuizMode];
}>();

const { t } = useI18n();

const options = computed(() => [
  { value: 'basic' as QuizMode, label: t('settings_page.basic') },
  { value: 'advanced' as QuizMode, label: t('settings_page.advanced') },
]);
</script>
