<template>
  <div class="space-y-1.5">
    <div class="flex items-center justify-between">
      <label class="t-caption-1 text-[var(--label-2)]">{{ t('quiz.your_reasoning') }}</label>
      <button
        class="chip text-[length:var(--text-caption-2)]"
        :disabled="disabled"
        @click="$emit('update:modelValue', t('quiz.not_sure_hint'))"
      >
        {{ t('quiz.not_sure') }}
      </button>
    </div>
    <textarea
      :value="modelValue"
      class="field field--area w-full resize-y min-h-[96px]"
      :placeholder="t('quiz.reasoning_placeholder')"
      :disabled="disabled"
      rows="4"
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
