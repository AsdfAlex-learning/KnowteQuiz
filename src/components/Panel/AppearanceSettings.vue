<template>
  <div class="space-y-6">
    <!-- Accent color -->
    <div class="space-y-2.5">
      <div class="flex items-baseline justify-between px-1">
        <label class="t-caption-1 font-semibold text-[var(--label-2)]">{{ t('appearance.accent_color') }}</label>
        <span class="t-caption-2 text-[var(--label-3)]">{{ t('appearance.follow_system') }}</span>
      </div>
      <div class="grid grid-cols-4 gap-2">
        <button
          v-for="preset in ACCENT_PRESETS"
          :key="preset.id"
          class="flex flex-col items-center gap-1.5 rounded-[var(--radius-lg)] border p-2.5 transition-colors"
          :class="
            modelValue.preset === preset.id
              ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
              : 'border-[var(--separator)] bg-[var(--bg-cell)] hover:bg-[var(--fill-2)]'
          "
          :aria-pressed="modelValue.preset === preset.id"
          @click="applyPreset(preset)"
        >
          <span
            class="w-5 h-5 rounded-full shadow-[inset_0_0_0_0.5px_rgba(0,0,0,0.15)]"
            :style="{ backgroundColor: preset.accent }"
          />
          <span class="t-caption-2 text-[var(--label)] truncate w-full text-center">{{
            translateEnum('appearance.accent', preset.id, preset.label)
          }}</span>
        </button>
      </div>
      <div class="flex items-center justify-between px-1">
        <label for="accent-color-input" class="t-caption-1 text-[var(--label-2)]">{{
          t('appearance.custom_accent')
        }}</label>
        <div class="flex items-center gap-2">
          <input
            id="accent-color-input"
            type="color"
            :value="modelValue.accent_color"
            class="h-7 w-10 rounded-[var(--radius-sm)] border border-[var(--separator)] bg-transparent cursor-pointer"
            @input="updateAccentColor"
          />
          <span class="t-caption-2 font-mono text-[var(--label-2)]">{{ modelValue.accent_color }}</span>
        </div>
      </div>
      <p class="t-caption-2 text-[var(--label-3)] px-1">{{ t('appearance.accent_hint') }}</p>
      <p v-if="isCustomAccent" class="t-caption-2 text-[var(--label-3)] px-1">{{ t('appearance.theme_custom') }}</p>
    </div>

    <!-- Wallpaper: image + video -->
    <div class="space-y-3">
      <h3 class="t-caption-1 font-semibold text-[var(--label-2)] px-1">{{ t('appearance.background_image') }}</h3>
      <div class="rounded-[var(--radius-lg)] bg-[var(--fill-2)] p-3 space-y-3">
        <div class="flex items-center gap-2">
          <input ref="fileInput" type="file" accept="image/*" class="hidden" @change="handleImageSelect" />
          <button class="btn btn--secondary" @click="fileInput?.click()">
            {{ t('appearance.choose_image') }}
          </button>
          <button
            v-if="modelValue.background_image"
            class="btn btn--plain text-[var(--color-error)]"
            @click="clearImage"
          >
            {{ t('appearance.clear_image') }}
          </button>
        </div>
        <p v-if="modelValue.background_image" class="t-caption-2 text-[var(--label-2)] truncate">
          {{ modelValue.background_image }}
        </p>
        <p v-if="imageError" role="alert" class="t-caption-2 text-[var(--color-error)]">
          {{ imageError }}
        </p>

        <div class="border-t border-[var(--separator)]" />

        <div class="flex items-center justify-between">
          <label class="t-caption-1 text-[var(--label-2)]">{{ t('appearance.background_video') }}</label>
          <span v-if="modelValue.background_video" class="badge" :class="videoStatusClass">
            {{ videoStatusText }}
          </span>
        </div>

        <div class="flex items-center gap-2">
          <input ref="videoInput" type="file" accept="video/mp4" class="hidden" @change="handleVideoSelect" />
          <button class="btn btn--secondary" @click="videoInput?.click()">
            {{ t('appearance.choose_video') }}
          </button>
          <button
            v-if="modelValue.background_video"
            class="btn btn--plain text-[var(--color-error)]"
            @click="clearVideo"
          >
            {{ t('appearance.clear_video') }}
          </button>
        </div>

        <p v-if="modelValue.background_video" class="t-caption-2 text-[var(--label-2)] truncate">
          {{ modelValue.background_video }}
        </p>
        <p v-if="videoError" role="alert" class="t-caption-2 text-[var(--color-error)]">
          {{ videoError }}
        </p>

        <!-- Playback controls -->
        <template v-if="modelValue.background_video">
          <div class="flex items-center gap-1.5 pt-2 border-t border-[var(--separator)]">
            <button
              v-if="!modelValue.video_playing"
              class="btn btn--icon"
              :title="t('appearance.play')"
              @click="playVideo"
            >
              <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor">
                <path d="M8 5v14l11-7z" />
              </svg>
            </button>
            <button v-else class="btn btn--icon" :title="t('appearance.pause')" @click="pauseVideo">
              <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor">
                <path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z" />
              </svg>
            </button>
            <button class="btn btn--icon" :title="t('appearance.stop')" @click="stopVideo">
              <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor">
                <path d="M6 6h12v12H6z" />
              </svg>
            </button>
            <button class="btn btn--icon" :title="t('appearance.resume')" @click="resumeVideo">
              <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor">
                <path d="M4 18l8.5-6L4 6v12zm9-12v12l8.5-6L13 6z" />
              </svg>
            </button>
            <span class="ml-auto t-caption-2 text-[var(--label-2)] tabular-nums">
              {{ t('appearance.current_time') }}: {{ formatTime(modelValue.video_time) }}
            </span>
          </div>

          <div class="flex gap-2">
            <button class="btn btn--secondary btn--sm flex-1" @click="switchToStatic">
              {{ t('appearance.switch_static') }}
            </button>
            <button class="btn btn--secondary btn--sm flex-1" @click="switchToWallpaper">
              {{ t('appearance.switch_wallpaper') }}
            </button>
          </div>
        </template>
      </div>
      <p class="t-caption-2 text-[var(--label-3)] px-1">{{ t('appearance.wallpaper_hint') }}</p>
    </div>

    <!-- Readability Overlay -->
    <div v-if="modelValue.background_image || modelValue.background_video" class="space-y-2">
      <div class="flex items-center justify-between px-1">
        <label for="overlay-opacity-slider" class="t-caption-1 font-semibold text-[var(--label-2)]">
          {{ t('appearance.overlay') }}
        </label>
        <span class="t-caption-2 text-[var(--label-2)] font-mono">{{ modelValue.overlay_opacity }}%</span>
      </div>
      <div class="flex items-center gap-2 px-1">
        <span class="t-caption-2 text-[var(--label-3)] font-mono">0%</span>
        <input
          id="overlay-opacity-slider"
          type="range"
          min="0"
          max="50"
          step="1"
          class="flex-1"
          :value="modelValue.overlay_opacity"
          @input="updateOverlayOpacity"
        />
        <span class="t-caption-2 text-[var(--label-3)] font-mono">50%</span>
      </div>
    </div>

    <!-- Window glass -->
    <div class="space-y-3">
      <div class="flex items-center justify-between px-1">
        <label class="t-caption-1 font-semibold text-[var(--label-2)]">{{ t('appearance.glassmorphism') }}</label>
        <button
          class="switch"
          role="switch"
          :aria-checked="modelValue.glassmorphism.enabled"
          :aria-label="t('appearance.glassmorphism')"
          @click="toggleGlassmorphism"
        />
      </div>

      <template v-if="modelValue.glassmorphism.enabled">
        <div class="rounded-[var(--radius-lg)] bg-[var(--fill-2)] p-3 space-y-3">
          <!-- Opacity Slider -->
          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <label for="glass-opacity" class="t-caption-1 text-[var(--label-2)]">{{ t('appearance.opacity') }}</label>
              <span class="t-caption-2 text-[var(--label-2)] font-mono">{{ modelValue.glassmorphism.opacity }}%</span>
            </div>
            <input
              id="glass-opacity"
              type="range"
              min="0"
              max="100"
              :value="modelValue.glassmorphism.opacity"
              @input="updateOpacity"
            />
          </div>

          <!-- Blur Radius -->
          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <label for="glass-blur" class="t-caption-1 text-[var(--label-2)]">{{ t('appearance.blur') }}</label>
              <div class="flex items-center gap-1">
                <input
                  id="glass-blur"
                  type="number"
                  min="0"
                  max="60"
                  step="1"
                  class="field w-16 h-7 px-2 t-caption-2 font-mono"
                  :value="modelValue.glassmorphism.blur"
                  @input="updateBlur"
                />
                <span class="t-caption-2 text-[var(--label-2)]">px</span>
              </div>
            </div>
            <div class="flex items-center gap-2">
              <span class="t-caption-2 text-[var(--label-3)] font-mono">0px</span>
              <input
                type="range"
                min="0"
                max="60"
                step="1"
                class="flex-1"
                :aria-label="t('appearance.blur')"
                :value="modelValue.glassmorphism.blur"
                @input="updateBlur"
              />
              <span class="t-caption-2 text-[var(--label-3)] font-mono">60px</span>
            </div>
          </div>

          <!-- Scope Selector -->
          <div class="space-y-2">
            <label class="t-caption-1 text-[var(--label-2)]">{{ t('appearance.scope') }}</label>
            <div class="segmented">
              <button
                class="flex-1"
                :aria-pressed="modelValue.glassmorphism.scope === 'global'"
                @click="updateScope('global')"
              >
                {{ t('appearance.scope_global') }}
              </button>
              <button
                class="flex-1"
                :aria-pressed="modelValue.glassmorphism.scope === 'content'"
                @click="updateScope('content')"
              >
                {{ t('appearance.scope_content') }}
              </button>
            </div>
          </div>
        </div>

        <p class="t-caption-2 text-[var(--label-3)] px-1">{{ t('appearance.glass_hint') }}</p>
      </template>
    </div>

    <!-- Reset to Defaults -->
    <div>
      <button class="btn btn--secondary btn--block" @click="resetToDefaults">
        {{ t('appearance.reset_defaults') }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue';
import { useI18n } from '@/composables/useI18n';
import { requestStop, requestResume, resetVideoState } from '@/composables/useVideoBackground';
import { clampBlur } from '@/utils/glass';
import { translateEnum } from '@/utils/i18n';
import { ACCENT_PRESETS, type AccentPreset } from '@/utils/themes';
import { saveMediaFile } from '@/services/settings';
import type { ThemeConfig } from '@/types/settings';

const MAX_IMAGE_BYTES = 5 * 1024 * 1024;
const MAX_VIDEO_BYTES = 50 * 1024 * 1024;

const props = defineProps<{
  modelValue: ThemeConfig;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: ThemeConfig];
}>();

const { t } = useI18n();
const fileInput = ref<HTMLInputElement | null>(null);
const videoInput = ref<HTMLInputElement | null>(null);
const imageError = ref<string | null>(null);
const videoError = ref<string | null>(null);

const isCustomAccent = computed(
  () => props.modelValue.preset === 'custom' || !ACCENT_PRESETS.some((preset) => preset.id === props.modelValue.preset)
);

function applyPreset(preset: AccentPreset) {
  emit('update:modelValue', {
    ...props.modelValue,
    preset: preset.id,
    accent_color: preset.accent,
  });
}

const videoStatusText = computed(() => {
  if (!props.modelValue.background_video) return '';
  if (props.modelValue.video_playing) return t('appearance.status_playing');
  return t('appearance.status_paused');
});

const videoStatusClass = computed(() => {
  if (props.modelValue.video_playing) return 'badge--success';
  return 'badge--warning';
});

function formatTime(seconds: number): string {
  const mins = Math.floor(seconds / 60);
  const secs = Math.floor(seconds % 60);
  return `${mins.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`;
}

function updateAccentColor(e: Event) {
  const target = e.target as HTMLInputElement;
  emit('update:modelValue', {
    ...props.modelValue,
    preset: 'custom',
    accent_color: target.value,
  });
}

async function handleImageSelect(e: Event) {
  const target = e.target as HTMLInputElement;
  const file = target.files?.[0];
  if (!file) return;

  if (file.size > MAX_IMAGE_BYTES) {
    imageError.value = t('appearance.image_too_large');
    target.value = '';
    return;
  }
  imageError.value = null;

  try {
    const saved = await saveMediaFile(file, 'image');
    emit('update:modelValue', {
      ...props.modelValue,
      background_image: saved.path,
    });
  } catch (err) {
    imageError.value = err instanceof Error ? err.message : String(err);
  }
}

function clearImage() {
  imageError.value = null;
  emit('update:modelValue', {
    ...props.modelValue,
    background_image: null,
  });
  if (fileInput.value) {
    fileInput.value.value = '';
  }
}

async function handleVideoSelect(e: Event) {
  const target = e.target as HTMLInputElement;
  const file = target.files?.[0];
  if (!file) return;

  if (file.size > MAX_VIDEO_BYTES) {
    videoError.value = t('appearance.video_too_large');
    target.value = '';
    return;
  }
  videoError.value = null;
  resetVideoState();

  try {
    const saved = await saveMediaFile(file, 'video');
    emit('update:modelValue', {
      ...props.modelValue,
      background_video: saved.path,
      video_playing: true,
      video_time: 0,
    });
  } catch (err) {
    videoError.value = err instanceof Error ? err.message : String(err);
  }
}

function clearVideo() {
  videoError.value = null;
  resetVideoState();
  emit('update:modelValue', {
    ...props.modelValue,
    background_video: null,
    video_playing: false,
    video_time: 0,
  });
  if (videoInput.value) {
    videoInput.value.value = '';
  }
}

function playVideo() {
  emit('update:modelValue', {
    ...props.modelValue,
    video_playing: true,
  });
}

function pauseVideo() {
  emit('update:modelValue', {
    ...props.modelValue,
    video_playing: false,
  });
}

function stopVideo() {
  requestStop();
  emit('update:modelValue', {
    ...props.modelValue,
    video_playing: false,
  });
}

function resumeVideo() {
  requestResume();
  emit('update:modelValue', {
    ...props.modelValue,
    video_playing: true,
  });
}

function switchToStatic() {
  requestStop();
  emit('update:modelValue', {
    ...props.modelValue,
    video_playing: false,
  });
}

function switchToWallpaper() {
  requestStop();
  emit('update:modelValue', {
    ...props.modelValue,
    background_video: null,
    video_playing: false,
    video_time: 0,
    background_image: props.modelValue.background_image,
  });
}

function toggleGlassmorphism() {
  emit('update:modelValue', {
    ...props.modelValue,
    glassmorphism: {
      ...props.modelValue.glassmorphism,
      enabled: !props.modelValue.glassmorphism.enabled,
    },
  });
}

function updateOpacity(e: Event) {
  const target = e.target as HTMLInputElement;
  emit('update:modelValue', {
    ...props.modelValue,
    glassmorphism: {
      ...props.modelValue.glassmorphism,
      opacity: Number(target.value),
    },
  });
}

function updateBlur(e: Event) {
  const target = e.target as HTMLInputElement;
  emit('update:modelValue', {
    ...props.modelValue,
    glassmorphism: {
      ...props.modelValue.glassmorphism,
      blur: clampBlur(target.value),
    },
  });
}

function updateScope(scope: 'global' | 'content') {
  emit('update:modelValue', {
    ...props.modelValue,
    glassmorphism: {
      ...props.modelValue.glassmorphism,
      scope,
    },
  });
}

function updateOverlayOpacity(e: Event) {
  const target = e.target as HTMLInputElement;
  emit('update:modelValue', {
    ...props.modelValue,
    overlay_opacity: Number(target.value),
  });
}

function resetToDefaults() {
  imageError.value = null;
  videoError.value = null;
  resetVideoState();
  emit('update:modelValue', {
    preset: 'blue',
    background_color: '',
    accent_color: '#007aff',
    background_image: null,
    glassmorphism: {
      enabled: false,
      opacity: 40,
      blur: 40,
      scope: 'global',
    },
    overlay_opacity: 0,
    background_video: null,
    video_playing: false,
    video_time: 0,
  });
}
</script>
