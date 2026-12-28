<template>
  <div class="space-y-3">
    <div
      v-for="(msg, i) in messages"
      :key="i"
      class="flex"
      :class="msg.role === 'ai' ? 'justify-start' : 'justify-end'"
    >
      <div
        class="max-w-[85%] rounded-[var(--radius-lg)] px-3 py-2 t-footnote leading-relaxed"
        :class="
          msg.role === 'ai'
            ? 'bg-[var(--fill-2)] text-[var(--label)]'
            : 'bg-[var(--accent-fill)] text-[var(--accent-on)]'
        "
      >
        <p class="whitespace-pre-wrap">{{ msg.content }}</p>

        <!-- Blind spots from AI -->
        <div v-if="msg.blind_spots?.length" class="mt-2 pt-2 border-t border-[var(--separator)]">
          <div v-for="(spot, j) in msg.blind_spots" :key="j" class="flex items-center gap-1.5 mb-1">
            <span class="badge badge--error">{{ spot.severity }}</span>
            <span class="t-caption-1 text-[var(--accent-text)]">{{ spot.tag }}</span>
          </div>
        </div>

        <!-- Follow-up question -->
        <p
          v-if="msg.follow_up"
          class="mt-2 t-caption-1 text-[var(--label-2)] italic border-t border-[var(--separator)] pt-2"
        >
          {{ msg.follow_up }}
        </p>

        <!-- Optional whiteboard explanation: the agent attaches these only when
             the concept really needs a visual. Expanded by default since that
             judgment already means "necessary"; the learner can tuck it away. -->
        <div v-if="msg.whiteboard_blocks?.length" class="mt-2 pt-2 border-t border-[var(--separator)]">
          <button
            class="btn btn--plain btn--sm"
            :data-testid="`diagnosis-whiteboard-toggle-${i}`"
            @click="toggleWhiteboard(i)"
          >
            {{ isWhiteboardOpen(i) ? t('quiz.whiteboard_hide') : t('quiz.whiteboard_show') }}
          </button>
          <WhiteboardBlocks v-if="isWhiteboardOpen(i)" :blocks="msg.whiteboard_blocks" class="mt-2" />
        </div>
      </div>
    </div>

    <!-- AI is thinking -->
    <div v-if="submitting" class="flex items-center gap-2 px-1">
      <div class="w-3 h-3 border-2 border-[var(--accent)] border-t-transparent rounded-full animate-spin" />
      <span class="t-caption-1 text-[var(--label-2)]">{{ phaseLabel }}</span>
    </div>

    <!-- User reply input -->
    <div v-if="active && !completed" class="flex gap-2">
      <input
        v-model="reply"
        class="field flex-1"
        :placeholder="t('quiz.reply_placeholder')"
        @keydown.enter="handleEnter"
      />
      <button class="btn btn--prominent" :disabled="!reply.trim() || submitting" @click="handleSubmit">
        {{ submitting ? t('common.loading') : t('quiz.submit') }}
      </button>
    </div>

    <!-- End diagnosis button -->
    <button
      v-if="active && !completed"
      class="btn btn--plain btn--block text-[length:var(--text-caption-1)]"
      data-testid="end-diagnosis"
      :disabled="endDisabled"
      @click="$emit('endDiagnosis')"
    >
      {{ finishable ? t('quiz.end_diagnosis_and_view_report') : t('quiz.skip_diagnosis') }}
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref } from 'vue';
import { useI18n } from '@/composables/useI18n';
import type { DiagnosisRound } from '@/types/diagnosis';
import WhiteboardBlocks from '@/components/Whiteboard/WhiteboardBlocks.vue';

const { t } = useI18n();

const props = defineProps<{
  messages: DiagnosisRound[];
  active: boolean;
  completed: boolean;
  /** False while no session exists yet, so ending can only skip the diagnosis. */
  finishable: boolean;
  submitting?: boolean;
  /** Ending needs a backend round-trip, so it waits for the running one. */
  endDisabled?: boolean;
  /** Current diagnosis stage reported by the backend, e.g. `requesting_model`. */
  phase?: string | null;
}>();

const phaseLabel = computed(() => {
  if (props.phase === 'requesting_model') return t('quiz.phase_requesting');
  if (props.phase === 'parsing_response') return t('quiz.phase_parsing');
  return t('common.loading');
});

const emit = defineEmits<{
  sendReply: [text: string];
  endDiagnosis: [];
}>();

const reply = ref('');

/** Whiteboards are expanded when they arrive (the agent only adds one when it
 * judged the visual necessary); this set tracks the ones the learner folded. */
const collapsedWhiteboards = reactive(new Set<number>());

function isWhiteboardOpen(index: number): boolean {
  return !collapsedWhiteboards.has(index);
}

function toggleWhiteboard(index: number) {
  if (collapsedWhiteboards.has(index)) {
    collapsedWhiteboards.delete(index);
  } else {
    collapsedWhiteboards.add(index);
  }
}

function handleEnter(event: KeyboardEvent) {
  if (event.isComposing || event.keyCode === 229) return;
  event.preventDefault();
  handleSubmit();
}

function handleSubmit() {
  const text = reply.value.trim();
  if (!text || props.submitting) return;
  emit('sendReply', text);
  reply.value = '';
}
</script>
