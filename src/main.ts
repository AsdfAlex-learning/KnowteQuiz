import { createApp, defineComponent, h } from 'vue';
import { createPinia } from 'pinia';
import App from './App.vue';
import AppErrorBoundary from './components/common/AppErrorBoundary.vue';
import './styles/main.css';
import './styles/obsidian.css';
import 'katex/dist/katex.min.css';
import 'highlight.js/styles/github-dark.css';

// The boundary sits above App so a render error in the shell still leaves a
// recoverable screen instead of a blank window.
const Root = defineComponent({
  render: () => h(AppErrorBoundary, null, { default: () => h(App) }),
});

const app = createApp(Root);
app.config.errorHandler = (err) => {
  console.error('[KnowteQuiz] unhandled error', err);
};
app.use(createPinia());
app.mount('#app');
