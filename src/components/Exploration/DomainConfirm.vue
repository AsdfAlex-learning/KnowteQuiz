<template>
  <div class="max-w-lg mx-auto space-y-4">
    <div>
      <h2 class="t-footnote font-semibold text-[var(--label)]">
        {{ t('exploration.domains_title') }}
      </h2>
      <p class="mt-1 t-caption-1 text-[var(--label-2)] leading-relaxed">
        {{ t('exploration.domains_hint') }}
      </p>
    </div>

    <div class="space-y-2">
      <div
        v-for="(domain, index) in draft"
        :key="domain.id"
        class="rounded-[var(--radius-md)] border border-[var(--separator)] bg-[var(--bg-cell)] p-2.5 space-y-1"
      >
        <input
          v-model="draft[index].title"
          type="text"
          class="field w-full"
          :aria-label="t('exploration.domain_name')"
        />
        <p class="t-caption-2 text-[var(--label-3)]">
          {{ t('exploration.domain_concept_count', { count: domain.concept_ids.length }) }}
        </p>
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <button class="btn btn--prominent" :disabled="confirming || draft.length === 0" @click="confirm">
        {{ t('exploration.domain_confirm') }}
      </button>
      <button v-if="draft.length > 1" class="btn btn--secondary" :disabled="confirming" @click="mergeAll">
        {{ t('exploration.domain_merge_all') }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, watch } from 'vue';
import { useI18n } from '@/composables/useI18n';
import type { Domain } from '@/types/exploration';

const props = defineProps<{
  domains: Domain[];
  confirming?: boolean;
}>();

const emit = defineEmits<{
  confirm: [domains: Domain[]];
}>();

const { t } = useI18n();
const draft = ref<Domain[]>([]);

watch(
  () => props.domains,
  (domains) => {
    draft.value = domains.map((domain) => ({ ...domain, concept_ids: [...domain.concept_ids] }));
  },
  { immediate: true, deep: true }
);

function confirm() {
  emit(
    'confirm',
    draft.value.map((domain) => ({ ...domain, title: domain.title.trim() }))
  );
}

function mergeAll() {
  const conceptIds: string[] = [];
  for (const domain of draft.value) {
    for (const id of domain.concept_ids) {
      if (!conceptIds.includes(id)) conceptIds.push(id);
    }
  }
  emit('confirm', [
    {
      id: 'd1',
      title: t('exploration.all_domains'),
      concept_ids: conceptIds,
    },
  ]);
}
</script>
