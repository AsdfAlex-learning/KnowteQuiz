import { defineConfig, devices } from '@playwright/test';

const APP_PORT = 14201;
const STUB_LLM_PORT = 14202;
const DATA_DIR = '/tmp/kq-e2e';

export default defineConfig({
  testDir: './e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['github'], ['html', { open: 'never' }]] : [['list'], ['html', { open: 'never' }]],
  use: {
    baseURL: `http://127.0.0.1:${APP_PORT}`,
    trace: 'on-first-retry',
    screenshot: 'only-on-failure',
    video: 'retain-on-failure',
  },
  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'] },
    },
  ],
  webServer: [
    {
      command: 'node e2e/support/stub-llm.mjs',
      url: `http://127.0.0.1:${STUB_LLM_PORT}/health`,
      env: { STUB_LLM_PORT: String(STUB_LLM_PORT) },
      reuseExistingServer: false,
      timeout: 30_000,
    },
    {
      // Hermetic data dir + dedicated port: never reuse whatever happens to be
      // listening on 14201 (it could be pointed at real user data).
      command:
        `rm -rf ${DATA_DIR} && ` +
        `npm run build && ` +
        `cd src-tauri && cargo build && ` +
        `./target/debug/knowtequiz --mode=web --port=${APP_PORT} --data-dir=${DATA_DIR}`,
      url: `http://127.0.0.1:${APP_PORT}/api/data/status`,
      reuseExistingServer: false,
      timeout: 600_000,
      stdout: 'ignore',
      stderr: 'pipe',
    },
  ],
});
