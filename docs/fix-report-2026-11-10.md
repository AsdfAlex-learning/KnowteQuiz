# KnowteQuiz 修复报告 — 2026-11-10

> 来源：`docs/review-2026-11-03.md` 的 P1/P2/P3 清单。
> 结论：**P1 的 7 项代码问题已全部修复；P2 修复 7/8（AppError 结构化契约保留为后续）；P3 修复 3/4（CI 的 audit/Windows/E2E/coverage 保留）。**
> 验证：前端 **53 文件 / 321 用例**、Rust **210 用例**、format/lint/build/fmt/clippy 全绿；Web 安全、备份域、SVG 沙箱已做真实 HTTP 实测。

---

## 1. P1 修复

### P1-1 Web Host 校验 + API Key 脱敏

- **代码**：
  - `src-tauri/src/web_server.rs` 新增 `host_is_allowed()` 与 `host_guard` 中间件，只接受 `127.0.0.1` / `localhost` / `[::1]`（带端口亦可），拒绝 DNS-rebinding 的任意 Host。
  - `GET /api/settings` 返回的 `llm.api_key` 置空，并新增 `llm.has_api_key`；`POST /api/settings` 在 key 为空时保留已存 key。
  - `test-connection` / `llm/models` 在收到空 key 的待测配置时回填已存 key。
  - 前端 `LlmConfig` 增加可选 `has_api_key`，密钥输入框显示“已保存密钥”提示（4 语言）。
- **测试**：`host_guard_allows_only_loopback_hosts`、`router_rejects_foreign_host_header`、`settings_route_redacts_api_key_and_preserves_it_on_save`、`content_is_json` 相关测试。
- **实测**：
  - `Host: evil.example:14300` → **403**；`Host: 127.0.0.1:14300` → **200**。
  - 无 Authorization 的 `GET /api/settings` → 200，`llm.api_key` 为空、`has_api_key=true`；把脱敏后的 body POST 回去，磁盘上的 key 仍保留。
  - 证据：`docs/fix-2026-11-10-webqa-evidence.json`。
- **保留项**：`/api/fs/dirs` 与 `/api/notes/scan` 仍允许本机进程浏览/扫描（文件夹选择器需要）。Host 校验已阻断 DNS-rebinding 的浏览器攻击；若要防同机进程，需要额外 token/cookie，属于后续加固。

### P1-2 备份域覆盖媒体、会话、探索与 LLM 运行

- **代码**：`storage.rs` 新增 `MANAGED_DATA_DIRS = ["media","sessions","exploration","llm_runs"]`；备份/恢复递归复制目录，恢复时先做 pre-restore 快照并替换目标目录；`data_status` 增加目录大小/最新 mtime；legacy 迁移同样复制这些目录。`.tmp` 与 symlink 被跳过。
- **测试**：`backup_and_restore_include_managed_directories`、`data_status_path_reports_managed_directories`。
- **实测**：`POST /api/data/backup` 返回 `exploration/`、`llm_runs/`、`media/`、`sessions/`、`settings.json`，且四类文件都存在于备份目录。

### P1-3 诊断/探索的 60s 硬超时

- **代码**：`llm_service.rs` 新增 `LLM_COMPLETION_TIMEOUT = 600s`；`quiz_engine::llm_exchange` 对每次 completion 请求设置 `.timeout(LLM_COMPLETION_TIMEOUT)`。`HTTP_CLIENT` 的 60s 仅保留给 models/test/probe 等控制面调用。
- **覆盖**：诊断初轮/追问/报告、探索摘要/图谱、quiz fixup 全部走 `llm_exchange`。

### P1-4 `--mode=both` 端口冲突

- **代码**：`lib.rs` 的 `run_both` 在线程内只记录 `Web server failed (desktop mode continues)`，不再 `process::exit(1)`；web-only 模式仍保留非零退出。

### P1-5 Web 模式主题媒体 URL

- **代码**：新增 `src/utils/media.ts`：
  - `webMediaUrlForName(name)` → `/api/data/media?name=...`
  - `webMediaUrlFromPath(path)` → 把旧设置里的绝对路径迁移为 media URL。
  - `saveMediaBytes` 在 web 模式返回 URL；`stores/settings.ts` 在加载时迁移旧绝对路径。
- **测试**：`src/utils/media.test.ts`、`src/services/settings.test.ts`。
- **效果**：Web 模式壁纸/视频不再请求 `/Users/.../media/...` 而 404。

### P1-6 SM-2 UTC 统一

- **代码**：
  - Rust：`last_reviewed_at = Utc::now().to_rfc3339()`；`sm2_update(..., now: DateTime<Utc>)`；`filter_mistakes` 的 today 用 UTC。
  - TS：`sm2Update(..., now = new Date())` 用 `Date.UTC` 做日期加法。
- **测试**：Rust `sm2_update_matches_shared_golden_vectors` 现在用固定 UTC 时刻比较日期；TS `sm2.test.ts` 固定 `2026-01-01T23:30:00Z` → `2026-01-09`；`last_reviewed_at` 断言 RFC3339 offset 为 0。

### P1-7 重复错题保留 SM-2 进度

- **代码**：
  - `save_mistake` 返回合并后的 `MistakeEntry`；`upsert_mistake` 返回 `(Vec, MistakeEntry)`；`merge_mistake` 保留旧 `id/created_at/review_count/last_reviewed_at/ease_factor/interval_days/next_review_date`，内容字段用新值。
  - 前端 `saveMistake` 返回 entry；`stores/mistakes.ts` 按返回 id + 自然键（note_path + 归一化 question + mode）替换本地行。
- **测试**：Rust `save_mistake_preserves_sm2_progress_for_duplicate`；前端 `uses the backend merged entry and removes the duplicate natural key`。

---

## 2. P2 修复

| 项 | 修复 | 测试/证据 |
|---|---|---|
| P2-1 probe 判定 | 解析 `choices[0].message.content` 是否为 JSON，而不是只解析 API envelope；测试 `response_format_probe_requires_json_content_not_just_api_envelope` | Rust test |
| P2-2 诊断 follow-up 竞态 | `diagnose_follow_up` 在 `conversation.is_empty()` 时返回 “no initial turn yet”；web handler 转成 SSE error；测试 `follow_up_rejects_session_without_initial_turn` | Rust test |
| P2-3 media GC | `cleanup_orphaned_media` 启动时删除未被 theme settings 引用的 media 文件；`lib.rs` / `web_server::start` 调用 | `cleanup_orphaned_media_keeps_*` |
| P2-4 会话 `.bak/.tmp` | diagnosis/exploration cleanup 现在按后缀处理 `.json.bak`/`.json.tmp`，只把真实 `.json` 计入 deleted_count | 两个 cleanup 测试 |
| P2-5 SVG 资产 | `read_note_asset_handler` 对 `image/svg+xml` 加 `Content-Security-Policy: sandbox` | Rust `read_note_asset_route_sandboxes_svg` + live 200/CSP |
| P2-6 默认 UI 语言 | 生产默认 `zh-CN`（Rust/TS 对齐）；测试 setup 显式用 `en`，保留既有英文断言 | `defaults.test.ts` + Rust config test |
| P2-8 阻塞 IO | Tauri settings/mistake 命令与 web settings/mistakes handler 统一 `spawn_blocking` | compile + tests |
| P2-7 AppError 结构化 | **未改**：需要跨前后端的错误契约迁移；当前保持字符串序列化，避免一次破坏所有调用方。列为后续。 | — |

---

## 3. P3 修复

- 删除未跟踪的 `src/test/mocks 2.ts`（与 `src/test/mocks.ts` 完全相同）。
- README / README.zh-CN / TECH_SPEC 测试计数更新为 **210 Rust / 321 前端（53 文件）**；`AGENTS.md` 断链改为 `CONTRIBUTING.md` + `CONTEXT.md`。
- CI：frontend 增加 `npm run format:check`；smoke 脚本在两次启动后加 `trap 'kill "$SERVER_PID" ...' EXIT`，失败时不会遗留 server。
- 保留：CI 的 audit / Windows blocking / E2E / coverage 门槛需要在 CI 环境单独验证，未在本轮加入。

---

## 4. 未完成 / 需要环境操作

1. **P1-8 Agent 运行态**：`~/.omo/omo.jsonc`（10 categories + 7 agents）与 `~/.omo/agent/settings.json` 已全部指向 `opencode-go/deepseek-v4.1-flash`，读回无其他模型；但当前 host（PID 62457，启动早于修改）缓存旧 category，子任务实际回退到 `deepseek/deepseek-flash` / xiaomi，并报 `opencode-go/... is not signed in`。**重启 OmO 或重新登录 OpenCode Go 后再验证子任务 `PI_MODEL/PI_PROVIDER`。** 主会话本身已是该模型。
2. **P2-7**：AppError 仍序列化为字符串；前端无法按 kind 分支。建议单独做错误契约迁移。
3. **P3-4 剩余**：audit、Windows blocking、E2E、coverage threshold。
4. **P1-1 保留项**：`fs/dirs`/`notes/scan` 的本机枚举仍开放（Host guard 已阻断网络来源）；如需同机进程隔离，再加 token。

---

## 5. 验证记录

```text
# Frontend
npm run format:check  → pass
npm run test:unit     → 53 files / 321 tests passed
npm run lint          → exit 0
npm run build         → exit 0

# Rust
cargo fmt --all -- --check → exit 0
cargo test                 → 210 passed; 0 failed
cargo clippy --all-targets -- -D warnings → exit 0

# Live web QA (127.0.0.1:14300, temp data dir)
Host: evil.example:14300        → 403
Host: 127.0.0.1:14300           → 200
GET /api/settings (no auth)     → 200; api_key=""; has_api_key=true
POST redacted settings          → 200; key preserved on disk
POST /api/data/backup           → 200; backup contains media/, sessions/, exploration/, llm_runs/
GET /api/notes/asset?*.svg      → 200; Content-Type image/svg+xml; CSP sandbox
# Evidence: docs/fix-2026-11-10-webqa-evidence.json
# Teardown: server killed; lsof :14300 empty; pgrep knowtequiz empty
```

> 测试 setup（`src/test/setup.ts`）把组件测试的默认 UI 语言固定为 `en`，生产默认仍是 `zh-CN`；这样既保留既有英文断言，又修复了 TS/Rust 默认值漂移。生产文件 `src/utils/defaults.ts` 的默认值为 `zh-CN`。

---

## 6. 主要改动文件

- 后端：`web_server.rs`、`storage.rs`、`mistake_service.rs`、`llm_service.rs`、`quiz_engine.rs`、`media_service.rs`、`diagnosis_session_service.rs`、`exploration/session_store.rs`、`commands/settings.rs`、`lib.rs`、`config.rs`。
- 前端：`utils/media.ts`、`utils/sm2.ts`、`services/mistake.ts`、`services/settings.ts`、`stores/mistakes.ts`、`stores/settings.ts`、`types/settings.ts`、`LLMConfigForm.vue`、4 个 locale、`defaults.ts`。
- 测试：新增/更新 Rust 与前端测试；`src/test/setup.ts`；`vitest.config.ts`。
- 文档/CI：READMEs、TECH_SPEC、`.github/workflows/ci.yml`。

> 本轮未创建 git commit（用户未要求）；改动保留在工作区供审查。

---

## 7. 2026-11-10 最终续修

在后续 review 轮次中继续完成了 P1/P2 剩余项与大部分 Batch C：

- 安全：state-changing Origin/Sec-Fetch-Site guard、CSP/X-Frame-Options/nosniff、CORS 方法补齐；Base URL 变化时不再复用旧 API key；Host guard 支持裸 `[::1]`/`::1`。
- 恢复/数据：`.complete`/`.incomplete` 标记、`pre-restore` 独立目录、失败回滚、重复 restore 不选 pre-restore、备份保留 10 份/pre-restore 5 份、`.bak` 恢复与损坏 primary 保护。
- 诊断：peek cache、per-session in-flight guard（409/SSE error）、报告落盘保留、GET 只读、POST 生成。
- 流式/AI：terminal-event 检查、SSE `data:` 无空格解析、非流式 JSON 回退、fixup 上下文、token 预算、重复 id 去重、reasoning 参数、base_url 归一化、prompt fencing、探索 enum/coverage/ref 校验、429/5xx 一次重试。
- 前端：quiz note 冻结、exploration session epoch、markdown 渲染、i18n kind 补齐、文件树 button/IME/删除确认/视频时间持久化、本地日期、media Range、外链安全、结构化 HTTP 错误解析。
- 最终验证：Rust **233 passed**、前端 **338 passed / 55 files**、build/lint/format/clippy/fmt 全绿、`npm audit --omit=dev` 0；真实 Web QA 见 `docs/fix-2026-11-10-final-webqa.md`。
- 保留项：Tauri fs capability 范围未收窄；`llm_runs` 坏记录仅跳过未计数；探索摘要仍取前 8000 字符且未在 UI 显示 fallback 计数；完整 npm audit（含 dev）仍有 22 个开发工具链漏洞。

