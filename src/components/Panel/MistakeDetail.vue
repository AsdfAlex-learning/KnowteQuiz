<template>
  <div class="space-y-4">
    <button class="btn btn--plain btn--sm -ml-2" @click="$emit('back')">
      <span>&larr;</span> {{ t('error_book.back_to_list') }}
    </button>

    <div class="space-y-3">
      <div>
        <span class="badge mb-2" :class="mistake.mode === 'advanced' ? 'badge--info' : 'badge--success'">
          {{ translateEnum('enums.mode', mistake.mode) }}
        </span>
        <MarkdownContent
          class="t-footnote font-medium text-[var(--label)] leading-relaxed"
          :content="mistake.question"
        />
      </div>

      <div class="bg-[var(--fill-2)] rounded-[var(--radius-lg)] p-3 space-y-2">
        <div class="flex items-center gap-2">
          <span class="t-caption-1 text-[var(--color-error)] font-medium">{{ t('error_book.your_answer') }}:</span>
          <MarkdownContent class="t-footnote text-[var(--label)]" :content="mistake.user_answer" />
        </div>
        <div class="flex items-center gap-2">
          <span class="t-caption-1 text-[var(--color-success)] font-medium">{{ t('error_book.correct') }}</span>
          <MarkdownContent class="t-footnote text-[var(--label)]" :content="mistake.correct_answer" />
        </div>
      </div>

      <div class="bg-[var(--fill-2)] rounded-[var(--radius-lg)] p-3">
        <h4 class="t-caption-1 font-semibold text-[var(--label-2)] mb-1">
          {{ t('error_book.explanation') }}
        </h4>
        <MarkdownContent class="t-footnote text-[var(--label)] leading-relaxed" :content="mistake.explanation" />
      </div>

      <div v-if="mistake.user_reasoning" class="bg-[var(--fill-2)] rounded-[var(--radius-lg)] p-3">
        <h4 class="t-caption-1 font-semibold text-[var(--label-2)] mb-1">
          {{ t('error_book.reasoning') }}
        </h4>
        <MarkdownContent
          class="t-footnote text-[var(--label-2)] leading-relaxed italic"
          :content="mistake.user_reasoning"
        />
      </div>

      <div v-if="parsedDiagnosis" class="bg-[var(--fill-2)] rounded-[var(--radius-lg)] p-3 space-y-3">
        <h4 class="t-caption-1 font-semibold text-[var(--accent-text)]">
          {{ t('quiz.diagnosis') }}
        </h4>

        <MarkdownContent
          v-if="parsedDiagnosis.summary"
          class="t-footnote text-[var(--label)] leading-relaxed"
          :content="parsedDiagnosis.summary"
        />

        <div v-if="parsedDiagnosis.blind_spots?.length" class="space-y-2">
          <div
            v-for="(spot, i) in parsedDiagnosis.blind_spots"
            :key="i"
            class="bg-[var(--bg-cell)] border border-[var(--separator)] rounded-[var(--radius-md)] p-2.5"
          >
            <div class="flex items-center gap-2 mb-1">
              <span class="badge badge--error">
                {{ spot.severity }}
              </span>
              <span class="t-caption-1 font-medium text-[var(--accent-text)]">{{ spot.tag }}</span>
            </div>
            <p class="t-caption-1 text-[var(--label-2)] leading-relaxed">{{ spot.description }}</p>
            <p v-if="spot.note_reference" class="t-caption-1 text-[var(--label-3)] mt-1 italic">
              {{ t('mistakes.ref') }} {{ spot.note_reference }}
            </p>
          </div>
        </div>

        <div v-if="parsedDiagnosis.overall_level" class="t-caption-1 text-[var(--color-warning)]">
          {{ t('quiz.overall_level') }}: {{ parsedDiagnosis.overall_level }}
        </div>

        <div v-if="parsedDiagnosis.next_steps?.length">
          <h5 class="t-caption-1 text-[var(--label-2)] mb-1">{{ t('quiz.next_steps_label') }}</h5>
          <ul class="t-caption-1 text-[var(--label-2)] space-y-0.5 list-disc list-inside">
            <li v-for="(step, i) in parsedDiagnosis.next_steps" :key="i">{{ step }}</li>
          </ul>
        </div>
      </div>
    </div>

    <button class="btn btn--tinted btn--block" @click="$emit('openNote', mistake.note_path)">
      {{ t('error_book.open_note') }}
    </button>

    <div class="space-y-2">
      <div class="flex items-center gap-2">
        <span class="t-caption-1 text-[var(--label-2)]" data-testid="review-count">{{
          t('error_book.review_count', { count: mistake.review_count })
        }}</span>
        <span v-if="mistake.next_review_date" class="t-caption-2 text-[var(--label-3)]">
          {{ t('mistakes.next_review') }}: {{ formatNextReview(mistake.next_review_date) }}
        </span>
      </div>
      <div class="flex gap-2">
        <button
          class="flex-1 py-1.5 rounded-[var(--radius-sm)] t-caption-2 font-medium transition-colors disabled:cursor-wait"
          :class="
            isReviewing
              ? 'bg-[var(--fill-2)] text-[var(--label-3)]'
              : 'bg-[var(--tint-error)] text-[var(--color-error)] hover:opacity-80'
          "
          :disabled="isReviewing"
          data-testid="rate-0"
          @click="handleRate(0)"
        >
          {{ t('mistakes.again') }}
        </button>
        <button
          class="flex-1 py-1.5 rounded-[var(--radius-sm)] t-caption-2 font-medium transition-colors disabled:cursor-wait"
          :class="
            isReviewing
              ? 'bg-[var(--fill-2)] text-[var(--label-3)]'
              : 'bg-[var(--tint-warning)] text-[var(--color-warning)] hover:opacity-80'
          "
          :disabled="isReviewing"
          data-testid="rate-1"
          @click="handleRate(1)"
        >
          {{ t('mistakes.hard') }}
        </button>
        <button
          class="flex-1 py-1.5 rounded-[var(--radius-sm)] t-caption-2 font-medium transition-colors disabled:cursor-wait"
          :class="
            isReviewing
              ? 'bg-[var(--fill-2)] text-[var(--label-3)]'
              : 'bg-[var(--tint-success)] text-[var(--color-success)] hover:opacity-80'
          "
          :disabled="isReviewing"
          data-testid="rate-2"
          @click="handleRate(2)"
        >
          {{ t('mistakes.good') }}
        </button>
        <button
          class="flex-1 py-1.5 rounded-[var(--radius-sm)] t-caption-2 font-medium transition-colors disabled:cursor-wait"
          :class="
            isReviewing
              ? 'bg-[var(--fill-2)] text-[var(--label-3)]'
              : 'bg-[var(--tint-info)] text-[var(--color-info)] hover:opacity-80'
          "
          :disabled="isReviewing"
          data-testid="rate-3"
          @click="handleRate(3)"
        >
          {{ t('mistakes.easy') }}
        </button>
      </div>
      <p v-if="reviewError" role="alert" class="t-caption-2 text-[var(--color-error)]">
        {{ reviewError }}
      </p>
      <span v-if="mistake.last_reviewed_at" class="t-caption-2 text-[var(--label-3)]">
        {{ t('error_book.last_reviewed', { date: formatLastReviewed(mistake.last_reviewed_at) }) }}
      </span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from '@/composables/useI18n';
import { parseLocalDateOnly } from '@/utils/date';
import { translateEnum } from '@/utils/i18n';
import MarkdownContent from '@/components/common/MarkdownContent.vue';
import type { MistakeEntry } from '@/types/mistake';
import type { DiagnosisReport } from '@/types/diagnosis';
import { useMistakeStore } from '@/stores/mistakes';

const { t } = useI18n();

const props = defineProps<{
  mistake: MistakeEntry;
}>();

defineEmits<{
  back: [];
  openNote: [path: string];
}>();

const mistakeStore = useMistakeStore();
const isReviewing = computed(() => mistakeStore.isReviewing(props.mistake.id));
const reviewError = computed(() => mistakeStore.reviewErrorFor(props.mistake.id));

async function handleRate(quality: number) {
  await mistakeStore.markReviewed(props.mistake.id, quality);
}

function formatLastReviewed(dateStr: string): string {
  const d = new Date(dateStr);
  return d.toLocaleDateString(undefined, {
    month: 'short',
    day: 'numeric',
  });
}

function formatNextReview(dateStr: string): string {
  const d = parseLocalDateOnly(dateStr);
  if (!d) return dateStr;
  return d.toLocaleDateString(undefined, {
    month: 'short',
    day: 'numeric',
  });
}

const parsedDiagnosis = computed<DiagnosisReport | null>(() => {
  if (!props.mistake.diagnosis) return null;
  try {
    const diagnosis =
      typeof props.mistake.diagnosis === 'string' ? JSON.parse(props.mistake.diagnosis) : props.mistake.diagnosis;

    return diagnosis.final_report ?? diagnosis;
  } catch {
    return null;
  }
});
</script>
