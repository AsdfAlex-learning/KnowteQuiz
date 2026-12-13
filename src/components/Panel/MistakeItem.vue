<template>
  <button
    class="w-full text-left px-3 py-2.5 rounded-[var(--radius-md)] transition-colors group"
    :class="active ? 'bg-[var(--fill-2)]' : 'hover:bg-[var(--fill-2)]'"
    data-testid="mistake-item"
    @click="$emit('select', mistake.id)"
  >
    <div class="flex items-start justify-between gap-2">
      <MarkdownContent
        class="t-footnote text-[var(--label)] leading-snug line-clamp-2 flex-1"
        :content="mistake.question"
      />
      <span class="badge shrink-0 mt-0.5" :class="mistake.mode === 'advanced' ? 'badge--info' : 'badge--success'">
        {{ translateEnum('enums.mode', mistake.mode) }}
      </span>
    </div>
    <p class="t-caption-2 text-[var(--label-3)] mt-1">
      {{ formattedDate }}
      <span
        v-if="mistake.review_count > 0"
        class="ml-2 text-[var(--color-success)]"
        :title="t('error_book.review_count', { count: mistake.review_count })"
      >
        ✓{{ mistake.review_count }}
      </span>
      <span v-if="isDue" class="ml-2 badge badge--error">
        {{ t('mistakes.due') }}
      </span>
    </p>
  </button>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from '@/composables/useI18n';
import { isDueOnOrBefore } from '@/utils/date';
import { translateEnum } from '@/utils/i18n';
import MarkdownContent from '@/components/common/MarkdownContent.vue';
import type { MistakeEntry } from '@/types/mistake';

const { t } = useI18n();

const props = defineProps<{
  mistake: MistakeEntry;
  active: boolean;
}>();

defineEmits<{
  select: [id: string];
}>();

const formattedDate = computed(() => {
  const d = new Date(props.mistake.created_at);
  return d.toLocaleDateString(undefined, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
});

const isDue = computed(() =>
  props.mistake.next_review_date ? isDueOnOrBefore(props.mistake.next_review_date) : false
);
</script>
