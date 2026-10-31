<template>
  <div v-mermaid class="quiz-md" v-html="html" />
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { renderQuizMarkdown } from '@/utils/markdown';
import { vMermaid } from '@/directives/mermaidDirective';

const props = defineProps<{
  content: string;
}>();

const html = computed(() => renderQuizMarkdown(props.content));
</script>
