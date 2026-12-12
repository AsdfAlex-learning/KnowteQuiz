<template>
  <div v-if="report" class="space-y-4">
    <!-- Summary -->
    <div class="bg-[var(--fill-2)] rounded-[var(--radius-lg)] p-4">
      <div v-if="props.noteTitle" class="flex items-center gap-2 mb-2">
        <span class="t-caption-1 text-[var(--label-2)]">{{ t('quiz.source_note') }}:</span>
        <span class="t-caption-1 text-[var(--label)] font-medium">{{ props.noteTitle }}</span>
      </div>
      <h3 class="t-caption-1 font-semibold text-[var(--label-2)] mb-2">
        {{ t('quiz.diagnosis_report') }}
      </h3>
      <MarkdownContent class="t-footnote text-[var(--label)] leading-relaxed" :content="report.summary" />
    </div>

    <!-- Overall level -->
    <div class="flex items-center gap-2 px-1">
      <span class="t-caption-1 text-[var(--label-2)]">{{ t('quiz.overall_level') }}:</span>
      <span class="badge" :class="levelClass">
        {{ report.overall_level }}
      </span>
    </div>

    <!-- Blind spot cards -->
    <div v-if="report.blind_spots.length" class="space-y-2">
      <h3 class="t-caption-1 font-semibold text-[var(--label-2)]">
        {{ t('quiz.blind_spots') }}
      </h3>
      <DiagnosisReportCard v-for="(spot, i) in report.blind_spots" :key="i" :spot="spot" />
    </div>

    <!-- Next steps -->
    <div v-if="report.next_steps.length" class="bg-[var(--fill-2)] rounded-[var(--radius-lg)] p-3">
      <h3 class="t-caption-1 font-semibold text-[var(--label-2)] mb-2">
        {{ t('quiz.next_steps') }}
      </h3>
      <ul class="space-y-1.5">
        <li
          v-for="(step, i) in report.next_steps"
          :key="i"
          class="flex items-start gap-2 t-footnote text-[var(--label)]"
        >
          <span class="text-[var(--accent-text)] mt-0.5 t-caption-1 tabular-nums">{{ i + 1 }}.</span>
          <MarkdownContent :content="step" />
        </li>
      </ul>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from '@/composables/useI18n';
import type { DiagnosisReport } from '@/types/diagnosis';
import DiagnosisReportCard from './DiagnosisReportCard.vue';
import MarkdownContent from '@/components/common/MarkdownContent.vue';

const { t } = useI18n();

const props = defineProps<{
  report: DiagnosisReport;
  noteTitle?: string | null;
  notePath?: string | null;
}>();

const levelClass = computed(() => {
  switch (props.report.overall_level) {
    case 'beginner':
      return 'badge--error';
    case 'intermediate':
      return 'badge--warning';
    case 'advanced':
      return 'badge--info';
    case 'expert':
      return 'badge--success';
    default:
      return '';
  }
});
</script>
