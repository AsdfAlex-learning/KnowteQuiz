<template>
  <div
    class="rounded-[var(--radius-md)] border border-[var(--separator)] bg-[var(--bg-cell)] p-3 space-y-2"
    data-testid="viz-function-plot"
  >
    <p v-if="spec.title" class="t-caption-1 font-medium text-[var(--label)]">{{ spec.title }}</p>

    <p v-if="error" role="alert" class="t-caption-1 text-[var(--color-error)]" data-testid="viz-error">
      {{ t('whiteboard.viz_error') }}
    </p>

    <template v-else>
      <svg
        viewBox="0 0 320 170"
        class="w-full h-auto text-[var(--accent)]"
        role="img"
        :aria-label="spec.title || 'function plot'"
        data-testid="viz-plot"
      >
        <!-- axes -->
        <line
          :x1="PAD"
          :y1="170 - PAD"
          :x2="320 - PAD"
          :y2="170 - PAD"
          class="stroke-[var(--separator)]"
          stroke-width="1"
        />
        <line :x1="PAD" :y1="PAD" :x2="PAD" :y2="170 - PAD" class="stroke-[var(--separator)]" stroke-width="1" />
        <!-- y-axis range labels (the scale is fixed per spec, not per slider move) -->
        <text :x="PAD + 2" :y="PAD + 6" class="fill-[var(--label-3)]" font-size="7">{{ formatTick(bounds.max) }}</text>
        <text :x="PAD + 2" :y="170 - PAD - 2" class="fill-[var(--label-3)]" font-size="7">
          {{ formatTick(bounds.min) }}
        </text>
        <!-- curve -->
        <polyline
          v-if="curvePoints"
          :points="curvePoints"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          data-testid="viz-curve"
        />
        <!-- annotations -->
        <g v-for="(annotation, i) in annotationMarks" :key="i">
          <circle :cx="annotation.cx" :cy="annotation.cy" r="2.5" class="fill-current" />
          <text
            :x="annotation.cx"
            :y="annotation.cy - 6"
            text-anchor="middle"
            class="fill-[var(--label-2)]"
            font-size="8"
          >
            {{ annotation.text }}
          </text>
        </g>
      </svg>

      <div v-if="variables.length" class="space-y-1.5">
        <label v-for="variable in variables" :key="variable.name" class="flex items-center gap-2 t-caption-1">
          <span class="w-24 shrink-0 truncate text-[var(--label-2)]" :title="variable.label || variable.name">
            {{ variable.label || variable.name }}
          </span>
          <input
            type="range"
            class="flex-1"
            :min="variable.min"
            :max="variable.max"
            :step="variable.step"
            :value="values[variable.name]"
            :data-testid="`viz-slider-${variable.name}`"
            @input="onSlide(variable.name, ($event.target as HTMLInputElement).value)"
          />
          <span class="w-12 shrink-0 text-right tabular-nums text-[var(--label)]">{{ values[variable.name] }}</span>
        </label>
      </div>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, watch } from 'vue';
import { useI18n } from '@/composables/useI18n';
import type { FunctionPlotSpec } from '@/types/whiteboard';
import { ExpressionError, compileExpression, sampleCurve } from '@/utils/mathExpr';

const props = defineProps<{
  spec: FunctionPlotSpec;
}>();

const { t } = useI18n();

const PAD = 14;

/** Default window: one period-ish of trig functions. */
const DEFAULT_X_RANGE: [number, number] = [0, 2 * Math.PI];

const variables = computed(() => props.spec.variables ?? []);

const xRange = computed<[number, number]>(() => {
  const range = props.spec.x_range;
  if (
    Array.isArray(range) &&
    range.length === 2 &&
    Number.isFinite(range[0]) &&
    Number.isFinite(range[1]) &&
    range[0] < range[1]
  ) {
    return [range[0], range[1]];
  }
  return DEFAULT_X_RANGE;
});

function initialValues(): Record<string, number> {
  const result: Record<string, number> = {};
  for (const variable of variables.value) {
    const fallback = Number.isFinite(variable.default) ? variable.default : variable.min;
    result[variable.name] = Math.min(variable.max, Math.max(variable.min, fallback));
  }
  return result;
}

const values = reactive<Record<string, number>>(initialValues());
watch(
  () => props.spec,
  () => {
    Object.assign(values, initialValues());
  },
  { deep: true }
);

// `x` is always available: function-plot expressions are curves over x.
const variableNames = computed(() => ['x', ...variables.value.map((v) => v.name)]);

const error = computed(() => {
  try {
    compileExpression(props.spec.expression, variableNames.value);
    return null;
  } catch (e) {
    return e instanceof ExpressionError ? e.message : String(e);
  }
});

const samples = computed(() => {
  if (error.value) return [];
  return sampleCurve(props.spec.expression, variableNames.value, { ...values }, xRange.value);
});

/** Y bounds come from reference sampling across each variable's min and max,
 * not from the current slider values: a fixed scale is what makes parameter
 * changes visible (auto-scaling would normalise an amplitude change away). */
const bounds = computed(() => {
  if (error.value) return { min: -1, max: 1 };
  let min = Number.POSITIVE_INFINITY;
  let max = Number.NEGATIVE_INFINITY;
  const defaults = initialValues();
  const settings: Array<Record<string, number>> = [defaults];
  for (const variable of variables.value) {
    for (const bound of [variable.min, variable.max]) {
      settings.push({ ...defaults, [variable.name]: bound });
    }
  }
  for (const setting of settings) {
    for (const [, y] of sampleCurve(props.spec.expression, variableNames.value, setting, xRange.value, 48)) {
      if (y < min) min = y;
      if (y > max) max = y;
    }
  }
  if (!Number.isFinite(min) || !Number.isFinite(max)) return { min: -1, max: 1 };
  if (min === max) return { min: min - 1, max: max + 1 };
  const pad = (max - min) * 0.1;
  return { min: min - pad, max: max + pad };
});

function toSvg(x: number, y: number): [number, number] {
  const [xMin, xMax] = xRange.value;
  const { min, max } = bounds.value;
  const sx = PAD + ((x - xMin) / (xMax - xMin)) * (320 - 2 * PAD);
  const sy = 170 - PAD - ((y - min) / (max - min)) * (170 - 2 * PAD);
  return [sx, sy];
}

const curvePoints = computed(() => {
  if (!samples.value.length) return '';
  return samples.value
    .map(([x, y]) => {
      const [sx, sy] = toSvg(x, y);
      return `${sx.toFixed(1)},${sy.toFixed(1)}`;
    })
    .join(' ');
});

const annotationMarks = computed(() => {
  if (error.value || !props.spec.annotations?.length) return [];
  return props.spec.annotations
    .map((annotation) => {
      const x = annotation.x;
      try {
        const evaluate = compileExpression(props.spec.expression, variableNames.value);
        const y = evaluate({ ...values, x });
        if (!Number.isFinite(y)) return null;
        const [cx, cy] = toSvg(x, y);
        return { cx, cy, text: annotation.text };
      } catch {
        return null;
      }
    })
    .filter((mark): mark is { cx: number; cy: number; text: string } => mark !== null);
});

function onSlide(name: string, raw: string) {
  const parsed = Number(raw);
  if (Number.isFinite(parsed)) values[name] = parsed;
}

/** Compact axis tick label: 2 decimals for small ranges, exponent for huge ones. */
function formatTick(value: number): string {
  const magnitude = Math.abs(value);
  if (magnitude >= 10000 || (magnitude > 0 && magnitude < 0.001)) return value.toExponential(1);
  return String(Math.round(value * 100) / 100);
}
</script>
