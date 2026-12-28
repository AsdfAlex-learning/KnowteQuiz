<template>
  <div class="space-y-4">
    <h3 class="t-caption-1 font-semibold text-[var(--label-2)] px-1">
      {{ t('settings_page.llm_config') }}
    </h3>

    <div class="space-y-3">
      <label class="block">
        <span class="t-caption-1 text-[var(--label-2)] mb-1 block">
          {{ t('settings_page.provider') }}
        </span>
        <select :value="selectedProviderId" class="field w-full" @change="handleProviderChange">
          <option value="custom">{{ t('settings_page.provider_custom') }}</option>
          <option v-for="preset in LLM_PROVIDER_PRESETS" :key="preset.id" :value="preset.id">
            {{ preset.label }}{{ preset.local ? ` (${t('settings_page.provider_local')})` : '' }}
          </option>
        </select>
        <p class="mt-1 t-caption-2 text-[var(--label-3)]">
          {{ t('settings_page.provider_hint') }}
        </p>
      </label>

      <label class="block">
        <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('settings_page.api_url') }}</span>
        <input
          :value="llm.base_url"
          class="field w-full font-mono"
          placeholder="https://api.example.com/v1"
          @input="update('base_url', ($event.target as HTMLInputElement).value)"
        />
      </label>

      <label class="block">
        <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('settings_page.api_key') }}</span>
        <input
          :value="llm.api_key"
          type="password"
          class="field w-full"
          placeholder="sk-..."
          @input="update('api_key', ($event.target as HTMLInputElement).value)"
        />
        <p v-if="selectedPreset && !selectedPreset.requiresApiKey" class="mt-1 t-caption-2 text-[var(--label-3)]">
          {{ t('settings_page.api_key_optional') }}
        </p>
        <p v-if="llm.has_api_key && !llm.api_key" class="mt-1 t-caption-2 text-[var(--label-3)]">
          {{ t('settings_page.api_key_saved_hint') }}
        </p>
      </label>

      <div class="block">
        <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('settings_page.model') }}</span>
        <div class="flex items-start gap-2">
          <div v-if="models.length > 0" class="flex-1 min-w-0 space-y-1.5">
            <select
              :value="modelSelectValue"
              class="field w-full font-mono"
              data-testid="llm-model-select"
              @change="handleModelSelect"
            >
              <option v-if="llm.model && !models.includes(llm.model) && !customModel" :value="llm.model">
                {{ llm.model }}
              </option>
              <option v-for="model in models" :key="model" :value="model">{{ model }}</option>
              <option value="__custom__">{{ t('settings_page.model_custom') }}</option>
            </select>
            <input
              v-if="customModel"
              :value="llm.model"
              class="field w-full font-mono"
              placeholder="model-name"
              data-testid="llm-model-custom"
              @input="update('model', ($event.target as HTMLInputElement).value)"
            />
          </div>
          <input
            v-else
            :value="llm.model"
            class="field flex-1 min-w-0 font-mono"
            placeholder="model-name"
            @input="update('model', ($event.target as HTMLInputElement).value)"
          />
          <button
            class="btn btn--secondary btn--sm shrink-0"
            :disabled="fetching || !llm.base_url.trim()"
            @click="fetchModels"
          >
            {{ fetching ? t('settings_page.fetching_models') : t('settings_page.fetch_models') }}
          </button>
        </div>
        <p
          v-if="modelsMessage"
          :role="modelsError ? 'alert' : 'status'"
          class="mt-1 t-caption-2"
          :class="modelsError ? 'text-[var(--color-error)]' : 'text-[var(--label-3)]'"
        >
          {{ modelsMessage }}
        </p>
      </div>

      <div class="grid grid-cols-2 gap-3">
        <label class="block">
          <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('settings_page.temperature') }}</span>
          <input
            :value="llm.temperature"
            type="number"
            step="0.1"
            min="0"
            max="2"
            class="field w-full"
            placeholder="0.7"
            @input="update('temperature', Number(($event.target as HTMLInputElement).value))"
          />
        </label>

        <label class="block">
          <span class="t-caption-1 text-[var(--label-2)] mb-1 block">{{ t('settings_page.max_tokens') }}</span>
          <input
            :value="llm.max_tokens"
            type="number"
            min="1"
            max="128000"
            class="field w-full"
            placeholder="4096"
            @input="update('max_tokens', Number(($event.target as HTMLInputElement).value))"
          />
        </label>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from '@/composables/useI18n';
import { listLlmModels } from '@/services/settings';
import { LLM_PROVIDER_PRESETS, findProviderPreset } from '@/utils/llmProviders';
import type { SettingsLLM } from '@/types/settings';

const { t } = useI18n();

const props = defineProps<{
  llm: SettingsLLM;
}>();

const emit = defineEmits<{
  'update:llm': [value: SettingsLLM];
}>();

const models = ref<string[]>([]);
const fetching = ref(false);
const modelsMessage = ref<string | null>(null);
const modelsError = ref(false);
// Once a list is available the field becomes a <select>; this flag switches
// to a free-text input for models the provider does not list.
const customModel = ref(false);

const selectedPreset = computed(() => findProviderPreset(props.llm.provider));
const selectedProviderId = computed(() => selectedPreset.value?.id ?? 'custom');
const modelSelectValue = computed(() => (customModel.value ? '__custom__' : props.llm.model));

function clearModels() {
  models.value = [];
  modelsMessage.value = null;
  modelsError.value = false;
  customModel.value = false;
}

function update(key: keyof SettingsLLM, value: string | number) {
  if (key === 'base_url' && value !== props.llm.base_url) {
    // Models fetched from a different endpoint no longer apply.
    clearModels();
  }
  emit('update:llm', { ...props.llm, [key]: value });
}

function handleProviderChange(event: Event) {
  const id = (event.target as HTMLSelectElement).value;
  const preset = findProviderPreset(id);
  clearModels();

  if (!preset) {
    emit('update:llm', { ...props.llm, provider: 'custom' });
    return;
  }

  emit('update:llm', {
    ...props.llm,
    provider: preset.id,
    base_url: preset.baseUrl,
    ...(preset.defaultModel ? { model: preset.defaultModel } : {}),
  });
}

function handleModelSelect(event: Event) {
  const value = (event.target as HTMLSelectElement).value;
  if (value === '__custom__') {
    customModel.value = true;
    return;
  }
  customModel.value = false;
  update('model', value);
}

async function fetchModels() {
  if (!props.llm.base_url.trim() || fetching.value) return;
  fetching.value = true;
  modelsMessage.value = null;
  modelsError.value = false;
  try {
    const list = await listLlmModels(props.llm);
    models.value = list;
    customModel.value = false;
    if (list.length === 0) {
      modelsMessage.value = t('settings_page.models_empty');
    } else {
      modelsMessage.value = t('settings_page.models_found', { count: list.length });
      if (!props.llm.model) {
        emit('update:llm', { ...props.llm, model: list[0] });
      }
    }
  } catch (error) {
    modelsError.value = true;
    modelsMessage.value = error instanceof Error ? error.message : String(error);
  } finally {
    fetching.value = false;
  }
}
</script>
