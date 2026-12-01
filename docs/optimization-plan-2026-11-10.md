# KnowteQuiz 优化方案 — 2026-11-10

> 来源：`docs/review-2026-11-10.md`（5 个 DeepSeek V4.1 Flash review lane + 主审复核 + 实跑证据）。
> 原则：先修 P1（安全/数据/核心功能），再修 P2（正确性/兼容性/可访问性），最后做 P3 快速项；结构性重构只列入后续，不在本轮强行拆大文件。
> 本轮不修改生产代码，直到你明确选择修复批次。

## 0. 批次与建议

| 批次 | 内容 | 建议 |
|---|---|---|
| A | 5 个 P1 | 必做；任何一项都不应留到下一轮 |
| B | P2 核心（安全/数据/前端行为/AI 兼容/性能/依赖） | **推荐与 A 一起做** |
| C | P3 快速项（低风险、单点、可测试） | 可在 A+B 之后做 |
| D | 结构重构 / CI 矩阵 / OS 级隔离 / 桌面 E2E | 单独排期，不在本轮硬塞 |

**推荐选择：A+B**。原因：A 关闭数据安全与核心功能风险；B 修复会直接误导用户或静默丢数据的路径；C 多为体验/打磨，可独立验证；D 改动面大，需要单独设计与回归窗口。

---

## Batch A — P1（5 项）

### A1. Web 模式来源校验 + 安全响应头（P1-1）
- 改动：`web_server.rs` 增加 state-changing Origin 策略（同源 loopback + 显式 allow-list；拒绝 `Origin:null` / `Sec-Fetch-Site:cross-site`；无 Origin 的本地 CLI 放行）；HTML/静态响应加 CSP `frame-ancestors 'none'`, `object-src 'none'`, `base-uri 'none'` + `X-Frame-Options: DENY` + `nosniff` + `Referrer-Policy`。
- 测试：evil Origin POST backup/restore/cleanup/media → 403；同源/无 Origin → 200；静态 headers 存在；preflight 不回归。
- 实跑：起临时 Web server，curl evil/同源/无 Origin 三组，记录状态与 header。

### A2. 桌面 asset protocol 启用（P1-2）
- 改动：`Cargo.toml` 加 `protocol-asset` feature；`tauri.conf.json` 加 `app.security.assetProtocol.enable=true` + scope（`$HOME/**`, `$APPDATA/**`, `$APPLOCALDATA/**`, `$DOCUMENT/**`, `$DOWNLOAD/**`, `$PICTURE/**`, `$VIDEO/**`）；CSP `img-src/media-src` 加 `asset: http://asset.localhost`。
- 测试：`cargo check` / build 通过；新增 config 断言（feature + assetProtocol + CSP）。
- 实跑：桌面应用打开含图片的笔记、设置壁纸、设置视频背景，截屏确认；若 GUI 启动成本过高，至少用真实 Tauri 构建 + 配置指纹验证，并在报告中标注未做 GUI 截屏的部分。

### A3. 设置加载失败禁止回写（P1-3）
- 改动：`stores/settings.ts` 增加 `loaded`；`queueUpdate/persistSettings` 在未加载时拒绝；失败时保留旧值（首次失败才默认）、暴露 `reloadSettings`；`App.vue` 或 SettingsModal 显示可重试提示。
- 测试：模拟 `getSettings` 失败后调用 `queueUpdate`，断言 `saveSettings` 未调用、settings 未被覆盖；重试成功后可写。

### A4. 恢复流程完整性（P1-4）
- 改动：
  - pre-restore 移到 `backups/pre-restore/`，latest 选择排除；
  - 备份完成写 `.complete`，失败清理/不入选；兼容旧目录；
  - 恢复失败用 pre-restore 回滚；
  - 前端 restore 前 `flushWrites`，恢复后 `loadSettings`；
  - Web/desktop restore 成功后清空 diagnosis 内存缓存。
- 测试：重复 restore 仍选中用户备份；半成品备份不被选中；restore 后 getSettings 被调用；cache 清空；失败回滚（可注入 copy 失败）。
- 实跑：临时数据目录 seed → backup → modify → restore → assert 文件内容/设置；连续 restore 两次断言不回到 pre-restore。

### A5. 流终止语义 + SSE 解析 + fixup 上下文（P1-5）
- 改动：
  - `generate_quiz_handler` 把 engine Err 转成 SSE Error；
  - 前端 `startQuiz/startDiagnosis` 在 await 后校验终态，未收到 done/error 则以“流意外结束”失败；
  - 后端解析 `data:` 兼容无空格，支持非 SSE JSON body（`choices[0].message.content`）；
  - chunk error 立即终止并记录 error；
  - fixup prompt 带 note/requirements，或本地修复 JSON。
- 测试：SSE parser 单测（有/无空格、CRLF、[DONE]、普通 JSON body）；前端 mock generateQuiz 只 resolve 不 done → 断言 idle+error；web handler 早期失败 → SSE error。
- 实跑：用 fake OpenAI server 返回 `data:{...}` 与普通 JSON，确认能生成题目；返回 500/断流，确认 UI 不卡死。

---

## Batch B — P2 核心（建议与 A 一起）

### B1. 数据备份/恢复
- B1.1 `debug/` 加入 `MANAGED_DATA_DIRS` + data status + README managed 表。
- B1.2 `mistakes.jsonl` 增加 `.bak` 回退；坏行隔离；备份 copy 失败上报。
- B1.3 `write_json_path` 复制 primary 前验证 JSON；损坏 primary 不覆盖好 `.bak`。
- B1.4 备份保留 N 份/总量；restore 改为 staging + rename（或至少失败回滚）。
- 测试：debug round-trip；bad line → backup recover；corrupt primary → backup 保持；retention；restore 失败回滚。

### B2. 诊断/探索并发与报告
- B2.1 `load_from_cache_or_disk` 改 peek，不 remove；initial 任务 push 后保存成功。
- B2.2 per-session in-flight guard（HashMap/一次性锁），并发 follow-up/report 返回 409/SSE error。
- B2.3 final report 保留（不随 session 删除）；GET report 幂等；显式删除只走 cleanup。
- 测试：interleaving initial+follow-up；并发 follow-up；report 重复读取；report 断线后仍可取。

### B3. 设置/前端状态
- B3.1 SettingsModal 只合并自己拥有的字段（ui_language/llm/quiz/theme_config），保留 workspace/layout/exploration/video_time 等并发字段。
- B3.2 restore 后 flush + reload + localSettings 重建。
- B3.3 `settings.persistSettings` 不再翻转全局 `loading`。
- 测试：弹窗打开期间 queueUpdate workspace，保存后仍保留；restore 后 store 为新值。

### B4. Quiz/Diagnosis 前端
- B4.1 quiz store 记录 `activeNotePath/Title`，生成时冻结；QuizSession/QuizResult 使用冻结值。
- B4.2 diagnosis error 回调加 `isLatest`；stream 结束无终态时失败。
- B4.3 exploration session epoch：所有 await 后校验 session id/epoch；close/open 递增。
- B4.4 诊断最后一轮 user reply 立即 append（不等 follow_up 回调）。
- 测试：切换笔记后错题/诊断仍用原笔记；关闭会话后 in-flight 不复活；旧 error 不清空新会话；report 前 user round 存在。

### B5. 渲染 / i18n / 可访问性
- B5.1 QuizResult/MistakeItem/MistakeDetail 用 `MarkdownContent` 渲染 question/answer/explanation。
- B5.2 补 `exploration_summary/graph/turn/repair/aside` 到 TS union + 4 locale + badge。
- B5.3 FileTreeItem 改 button/键盘可达；删除学习史加确认；补 4 locale key。
- B5.4 IME `isComposing` 守卫；textarea Enter/Shift+Enter 语义；Ctrl/Cmd+Enter 提交。
- B5.5 `video_time` 粗粒度持久化（10s + pause/stop/unmount）。
- 测试：markdown 公式渲染；locale key parity；tree Enter/Space；delete confirm；composition Enter 不提交；video time save 调用。

### B6. 时间 / 媒体性能
- B6.1 date-only 解析为本地日期（ErrorBook dueCount、MistakeDetail formatNextReview）。
- B6.2 Web media GET 改 `ServeFile`/流式 + Range + nosniff。
- 测试：TZ=America/Los_Angeles 显示 1/9；Range 206/Content-Range；大文件不整读（代码审查 + 响应头）。

### B7. Web 安全与文档/依赖
- B7.1 CORS allow-list 只用于只读 LLM-runs（或移除），state-changing 只允许同源 loopback；`fill_missing_api_key` 在 base_url 变化时不再复用旧 key。
- B7.2 doc_parser 源文件/解压/图片总量上限；超限报错；symlink 输出拒绝。
- B7.3 备份/媒体配额与限流（至少保留 N 份、media 总量上限）。
- B7.4 升级 markdown-it >=14.3.3；评估 katex 0.19.x 兼容性并跑渲染测试。
- B7.5 highlight.js 改 core + 常用语言或按需 import。
- B7.6 README/setup/start 的 Rust/Node 要求对齐；加 `engines`。

### B8. AI 兼容/解析
- B8.1 reasoning 模型：`max_completion_tokens`、省略 temperature；parameter 错误分类。
- B8.2 base_url normalize（strip /chat/completions|/models，补 /v1，拒绝 query/fragment）。
- B8.3 `response_format` 能力绑定 model；base_url/model 变化清除；429/402 分类。
- B8.4 quiz id 唯一化（非空且唯一才采用，否则 q_index）。
- B8.5 token 预算按 count 缩放；repair 带 note/requirements 或本地修复。
- B8.6 笔记 prompt 围栏 + system 规则；exploration enum 归一/repair；covered_concepts 只接受当前+next；source_refs basename 唯一 + snippet 子串校验。
- B8.7 summary fallback 计数并在 UI 提示；长笔记分块而非只取前 8000 字符。
- B8.8 `record.error` 去 URL/query；一次 429/5xx retry；诊断 user round 不丢。
- 测试：fake LLM transport 覆盖 reasoning 参数、base_url、SSE、非流式 JSON、重复 id、enum 漂移、覆盖 inflation、source refs、retry、redaction。

---

## Batch C — P3 快速项（可选）

- `doc_parser` image_dir 条件修正 + 有图测试。
- VideoBackground matchMedia 监听移除；MarkdownRenderer searchTimer 清理。
- ModeToggle labels 改 computed；`text-[length:var(--text-sm)]`；设置语言取消回滚；QuizGenerator 只 seed 一次；LlmRuns expand 加 id 校验；`selectedMistake` v-if 修正。
- ErrorBook due count 改后端 `due_count` 或文案限定“当前页”。
- folder picker 焦点陷阱/恢复。
- host guard 裸 `[::1]`；CORS allow DELETE；settings/import body limit。
- media GC 在 settings 缺失时跳过。
- GET report 改 POST 或幂等。
- export/import/probe 的同步 IO 移 `spawn_blocking`。
- llm_runs 坏记录计数/404；mistake 迁移锁 + `created_at` 解析排序；streak 用本地日期。
- AppError `{kind,message}`；Tauri fs scope 收窄；webview 外链 opener；debug 日志默认 opt-in；错误响应脱敏。
- CI：macOS job、Windows blocking、coverage threshold、audit、artifact；favicon/多尺寸 ico/setup stale dist/get_dist_dir。

---

## Batch D — 结构重构（单独排期，本轮不硬塞）

- 拆分 `web_server.rs`（2252 行）、`quiz_engine.rs`（1884 行）、`exploration/engine.rs`（1267 行）。
- 抽 `DiagnosisService` 共用 desktop/web；SM-2 单一实现或共享 golden fixture。
- E2E：Web 模式全流程（浏览/出题/诊断/探索/备份恢复）+ 桌面 Tauri 截图回归。
- OS 级本地 API 隔离（Unix socket / 单实例锁 / keychain）。
- updater/release workflow。

---

## 验收标准

### 通用门禁
- `npm test`、`npm run build`、`npm run lint` 全绿。
- `cargo test`、`cargo clippy --all-targets -- -D warnings`、`cargo fmt --all -- --check` 全绿。
- LSP/类型诊断无新增错误；不删/不跳过测试。
- 每个修复项至少一个能失败的回归测试（纯文案/常量除外）。

### 真实表面 QA
1. **CSRF**：临时 Web server，evil Origin POST backup/restore/cleanup/media → 403；同源/无 Origin → 200；静态响应 headers 正确。
2. **Asset protocol**：桌面构建后打开含图片的笔记、壁纸、视频背景，截屏确认；至少完成一次真实 Tauri 构建。
3. **设置失败**：构造 corrupt settings + corrupt bak，启动后触发 scroll save，断言磁盘文件未被默认值覆盖；重试后恢复。
4. **Restore**：seed → backup → modify → restore → 内容正确；连续 restore 两次不回 pre-restore；restore 后 UI/store 新值。
5. **Stream**：fake LLM server 返回 `data:{...}`、普通 JSON、500、断流；UI 分别出题/报错/不卡死。
6. **AI 兼容**：fake transport 断言 reasoning 参数、base_url、重复 id、enum 修复、coverage/source_refs。
7. **P2 前端**：浏览器中切换笔记后错题归属、关闭探索会话后的 in-flight、IME Enter、文件树键盘、外链、视频 resume。
8. **清理 receipt**：kill 所有 QA server/端口、删除 RUN_TMP、记录在报告。

### 停止条件
- 选定批次的所有项 PASS 且有证据；未做的项在报告中明确标注为 deferred，不伪装成完成。
