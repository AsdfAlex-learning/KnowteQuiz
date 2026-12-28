<template>
  <div class="space-y-2">
    <textarea
      v-model="text"
      rows="3"
      :placeholder="t('exploration.answer_placeholder')"
      :disabled="busy"
      class="field field--area w-full resize-none disabled:opacity-60"
      data-testid="exploration-input"
      @keydown.enter.exact="handleEnter"
      @keydown.ctrl.enter="handleCtrlEnter"
    ></textarea>
    <p class="t-caption-2 text-[var(--label-3)]">{{ t('exploration.command_hint') }}</p>
    <div class="flex items-center justify-between gap-3">
      <p class="t-caption-2 text-[var(--label-3)]">{{ t('exploration.answer_hint') }}</p>
      <button
        class="btn btn--prominent"
        :disabled="busy || !text.trim()"
        data-testid="exploration-send"
        @click="submit"
      >
        {{ busy ? t('exploration.thinking') : t('exploration.send') }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue';
import { useExplorationStore } from '@/stores/exploration';
import { useI18n } from '@/composables/useI18n';
import { parseExplorationCommand } from '@/utils/explorationCommands';

defineProps<{
  busy?: boolean;
}>();

const explorationStore = useExplorationStore();
const { t } = useI18n();
const text = ref('');

function isImeComposing(event: KeyboardEvent): boolean {
  return event.isComposing || event.keyCode === 229;
}

function handleEnter(event: KeyboardEvent) {
  if (isImeComposing(event)) return;
  event.preventDefault();
  void submit();
}

function handleCtrlEnter(event: KeyboardEvent) {
  if (isImeComposing(event)) return;
  event.preventDefault();
  void submit();
}

async function submit() {
  const value = text.value.trim();
  if (!value || explorationStore.thinking) return;

  const command = parseExplorationCommand(value);
  if (explorationStore.isReadOnly && command.kind !== 'btw') {
    explorationStore.error = t('exploration.readonly_hint');
    return;
  }
  let ok = false;
  switch (command.kind) {
    case 'answer':
      ok = await explorationStore.answer(command.text);
      break;
    case 'undo':
      ok = await explorationStore.undo();
      break;
    case 'redo':
      ok = await explorationStore.redo();
      break;
    case 'skip':
      ok = await explorationStore.skip();
      break;
    case 'end':
      ok = await explorationStore.finish();
      break;
    case 'btw':
      ok = await explorationStore.askAside(command.question);
      break;
  }
  if (ok) text.value = '';
}
</script>
