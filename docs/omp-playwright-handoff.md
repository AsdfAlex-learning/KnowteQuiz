# 交接：给 KnowteQuiz 接 Playwright E2E

> 这份文档是给 omp（或任何人）后续执行的任务书。前置结论：**不要用 MCP 方式接 Playwright**，见文末「已排除的方案」。

## 目标

现有 CI 的 `smoke-web` 只用 curl 验 API；需要一层真实浏览器 E2E，覆盖：打开笔记 → 出题 → 作答 → 错题入库 → 复习（SM-2）。

## 环境事实（先读，别猜）

- 应用有双运行时：Tauri 桌面 与 独立 Web 服务器（Axum，`src-tauri/src/web_server.rs`）。
- Web 模式启动：`./src-tauri/target/debug/knowtequiz --mode=web --port=14201 --data-dir=/tmp/kq-e2e`
  （`npm run web` 会先 build 前端再 `cargo run`，本地可用，CI 里建议分步）。
- 前端产物在 `dist/`，由后端静态托管；E2E 打的是 `http://127.0.0.1:14201`。
- 测试夹具：仓库根的 `fixture-notes/`（Markdown 笔记），勿修改。
- 用户数据必须隔离：始终用 `--data-dir=/tmp/kq-e2e`，测试前后可清空该目录。

## 要做的步骤

1. 安装依赖
   ```bash
   npm i -D @playwright/test
   npx playwright install --with-deps chromium   # CI 需要；本地可先只装 chromium
   ```

2. 新建 `playwright.config.ts`（根目录）
   - `testDir: './e2e'`
   - `use.baseURL: 'http://127.0.0.1:14201'`
   - `use.trace: 'on-first-retry'`，`retries: process.env.CI ? 1 : 0`
   - `webServer`: 命令建议
     `npm run build && cd src-tauri && cargo build && ./target/debug/knowtequiz --mode=web --port=14201 --data-dir=/tmp/kq-e2e`
     `timeout: 600_000`（Rust 首次编译慢），`reuseExistingServer: !process.env.CI`
   - 项目只配 chromium 即可，后续按需加 firefox/webkit。

3. 新建 `e2e/` 用例（保持 3–5 条，能稳定跑）
   - `app-loads.spec.ts`：打开首页，三栏骨架可见。
   - `note-reading.spec.ts`：扫描 `fixture-notes`（通过 UI 选择目录，或先用 API 设置 `workspace.root_path` 再刷新），打开一篇笔记，正文渲染出标题。
   - `quiz-flow.spec.ts`：选一篇笔记 → 基础模式出题 → 作答 → 判分结果出现。
   - `mistake-review.spec.ts`：答错后错题出现在错题本，评分后 `review_count` 增加。
   - 断言优先用可见文本与 `data-testid`；缺 `data-testid` 就补，别用脆弱的 CSS 层级。

4. 脚本与 CI
   - `package.json` 加：`"test:e2e": "playwright test"`、`"test:e2e:ui": "playwright test --ui"`。
   - `.github/workflows/ci.yml` 追加 job `e2e`（`needs: [frontend, backend]`）：装 Node 20 + 系统依赖（复用 `smoke-web` 的 apt 列表）+ 缓存 cargo + `npx playwright install --with-deps chromium` + `npx playwright test --reporter=github`；失败传 `playwright-report/` 与 `test-results/`。
   - `.gitignore` 增加 `playwright-report/`、`test-results/`、`blob-report/`。

5. 完成标准
   - 本地 `npm run test:e2e` 全绿，且重复跑 3 次不 flaky。
   - CI 上 `e2e` job 全绿；失败时能看到 trace。
   - 不新增对生产数据的读写，不改变现有 job 的行为。

## 已排除的方案（不要再试）

- **Claude 插件 `playwright@claude-plugins-official`**：omp 不读插件根目录的 `.mcp.json`，装了 `/mcp list` 仍为空。
- **项目根 `.mcp.json` 里配 `npx @playwright/mcp@latest`**：同样格式的自写 stdio MCP server 能被 omp 正常挂载并调用，但 Playwright MCP 就是注册不上（试过绝对路径 npx、`sh -c` 包装、`env.HOME`、30s 启动超时、`--headless`）。属于 omp 侧兼容问题，不要在这上面耗时间。
- 结论：用 **Playwright 测试框架（CLI）**，不要用浏览器 MCP。
