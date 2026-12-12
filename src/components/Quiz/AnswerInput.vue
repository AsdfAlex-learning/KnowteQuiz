<template>
  <div class="space-y-1.5">
    <label class="t-caption-1 text-[var(--label-2)] block">{{ t('settings_page.short_answer') }}</label>
    <textarea
      :value="modelValue"
      class="field field--area w-full resize-y min-h-[72px]"
      :placeholder="t('quiz.answer_placeholder')"
      :disabled="disabled"
      rows="3"
      @input="$emit('update:modelValue', ($event.target as HTMLTextAreaElement).value)"
    />
  </div>
</template>

<script setup lang="ts">
import { useI18n } from '@/composables/useI18n';

const { t } = useI18n();

defineProps<{
  modelValue: string;
  disabled?: boolean;
}>();

defineEmits<{
  'update:modelValue': [value: string];
}>();
</script>
