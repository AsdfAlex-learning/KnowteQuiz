<template>
  <button
    class="w-full text-left px-3 py-2.5 rounded-[var(--radius-lg)] border bg-[var(--bg-cell)] transition-all"
    :class="optionClasses"
    :disabled="disabled"
    @click="!disabled && $emit('select')"
  >
    <div class="flex items-start gap-2.5">
      <span
        class="shrink-0 w-6 h-6 rounded-[6px] flex items-center justify-center text-[length:var(--text-caption-1)] font-semibold mt-0.5"
        :class="letterClasses"
      >
        {{ letter }}
      </span>
      <MarkdownContent class="t-footnote leading-relaxed min-w-0" :class="textClasses" :content="text" />
    </div>
  </button>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import MarkdownContent from '@/components/common/MarkdownContent.vue';

export type OptionState = 'default' | 'selected' | 'correct' | 'incorrect';

const props = defineProps<{
  letter: string;
  text: string;
  state: OptionState;
  disabled?: boolean;
}>();

defineEmits<{
  select: [];
}>();

const optionClasses = computed(() => {
  switch (props.state) {
    case 'correct':
      return 'border-[var(--color-success)] bg-[var(--tint-success)]';
    case 'incorrect':
      return 'border-[var(--color-error)] bg-[var(--tint-error)]';
    case 'selected':
      return 'border-[var(--accent)] bg-[var(--accent-soft)]';
    default:
      return props.disabled
        ? 'border-[var(--border-subtle)] opacity-60'
        : 'border-[var(--separator)] hover:border-[var(--label-3)]';
  }
});

const letterClasses = computed(() => {
  switch (props.state) {
    case 'correct':
      return 'bg-[var(--color-success)] text-white';
    case 'incorrect':
      return 'bg-[var(--color-error)] text-white';
    case 'selected':
      return 'bg-[var(--accent-fill)] text-[var(--accent-on)]';
    default:
      return 'bg-[var(--fill-2)] text-[var(--label-2)]';
  }
});

const textClasses = computed(() => {
  switch (props.state) {
    case 'correct':
      return 'text-[var(--color-success)]';
    case 'incorrect':
      return 'text-[var(--color-error)]';
    case 'selected':
      return 'text-[var(--label)]';
    default:
      return 'text-[var(--label)]';
  }
});
</script>
