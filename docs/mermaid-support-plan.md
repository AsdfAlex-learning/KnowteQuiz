# Mermaid 图渲染支持 — 实施计划

> 状态：已实施（2026-10-31）；前端门禁与浏览器冒烟通过，尚未提交。
>
> 本文由 `docs/handoff-2026-10-31.md` 的摘要扩写而来，是本次 Mermaid 支持的权威实施计划。
> 相关文档：`TECH_SPEC.md`（整体架构）、`CONTEXT.md`（领域术语）、`docs/handoff-2026-10-31.md`（交接记录）。

---

## 0. 一句话形态

笔记、题目、诊断报告、探索白板里写下的 ` ```mermaid ` 围栏，会在客户端渲染成 SVG；
渲染失败时退回**转义后的源码 + 错误提示**，且不影响其余 Markdown 的显示。

---

## 1. 目标与非目标

### 目标

- 覆盖**全部 Markdown 表面**：阅读器、出题/结果、诊断、探索白板/旁支/回合。
- 只依赖 MIT 许可的 `mermaid` 包，不引入 GPL 实现，不从零写渲染器。
- 渲染失败可降级、可恢复；坏图不阻断整篇笔记。
- 主题跟随现有 6 套 VS Code 预设：dark → `dark`，light → `default`；切换主题后图自动重渲。
- 双运行时一致：Tauri 与 Axum Web 使用同一前端代码，无后端参与。
- 首屏不为 Mermaid 付出成本：动态 `import('mermaid')`，只有出现图时才加载。

### 非目标

- 不做 Mermaid 编辑器、不做图内交互（缩放/拖拽/导出），不做服务端预渲染。
- 不替代 `mermaidBridge` 的纯文本导出/导入逻辑（学习史仍只认缩进树，Mermaid 附录导入时忽略）。
- 不引入 `flowmaid`（GPL）或 `mermaid-rs-renderer` 作为运行时后端。
- 不改 Markdown 的 raw HTML 策略（仍为 `html: false`）。

---

## 2. 依赖与许可

| 项 | 决策 |
|---|---|
| 渲染器 | `mermaid` |
| 版本 | `^12.2.0`（安装时最新稳定版） |
| 许可 | MIT |
| 引入方式 | 动态 `import('mermaid')`，失败不影响应用启动 |
| 构建 | 由 Vite 自动切成独立异步 chunk（`mermaid.core` 约 693 kB / gzip 172 kB，图类型 chunk 再按需加载） |

已排除：

- `flowmaid` — GPL，与项目许可不兼容。
- `mermaid-rs-renderer` — 0.3.x 成熟度/兼容性不足，且会把渲染推到后端，破坏双运行时一致性。

---

## 3. 架构

````text
```mermaid 围栏
  │
  ├─ markdown-it fence 规则（installMermaidFence）
  │     └─ 源码经 escapeHtml 后放进 <template data-mermaid-source>
  │        输出占位结构，不产生任何可执行 HTML
  │
  ├─ 全局/本地指令 v-mermaid（mounted / updated）
  │     └─ renderMermaidIn(el)
  │           ├─ 读取 template.content.textContent（原始源码）
  │           ├─ 动态 import('mermaid')
  │           ├─ mermaid.initialize({ startOnLoad:false, securityLevel:'strict', theme })
  │           └─ mermaid.render(`mermaid-${seq}`, source)
  │
  ├─ 成功 → output.innerHTML = svg；block.dataset.mermaidState = 'rendered'
  └─ 失败 → output 清空；fallback 显示错误提示 + <pre><code>源码</code></pre>
```
````

### 3.1 占位结构（fence 规则输出）

```html
<div class="mermaid-block" data-mermaid-block>
  <template data-mermaid-source>graph TD; A--&gt;B</template>
  <div data-mermaid-output></div>
  <div data-mermaid-fallback hidden></div>
</div>
```

设计理由：

- 源码放在 `<template>` 里：不渲染、不进入文档树，阅读器搜索的 `TreeWalker` 不会命中隐藏源码。
- 失败时才把源码文本写进 fallback，避免“正常状态下也存在一份隐藏的可搜索文本”。
- 不使用 `data-mermaid-source="..."` 属性：长源码/引号/换行转义容易出错，`<template>` 更稳。
- `data-mermaid-state` 仅用于调试与测试（`loading` / `rendered` / `error`）。

### 3.2 渲染工具 API（`src/utils/mermaid.ts`）

```ts
installMermaidFence(md: MarkdownIt): void
renderMermaidIn(root: ParentNode, options?: { force?: boolean }): Promise<void>
rerenderMermaidIn(root?: ParentNode): Promise<void>   // force = true
getMermaidTheme(): 'dark' | 'light'
```

行为约束：

- 每个 block 用 `WeakMap` 记住 `{ source, theme }`；源码与主题都没变时**不重复渲染**（幂等）。
- 全局递增 `seq` 生成 `mermaid-<seq>`，避免多图 id 冲突。
- 每轮渲染带序号；异步返回后若该 block 已开始更新一轮，旧结果直接丢弃（防竞态）。
- `mermaid.initialize` 每次渲染前调用，配置：`startOnLoad: false`、`securityLevel: 'strict'`、`suppressErrorRendering: true`、`theme`。
- 渲染失败只影响当前 block，不抛出到组件层。

### 3.3 指令（`src/directives/mermaid.ts`）

```ts
export const vMermaid: ObjectDirective<HTMLElement> = {
  mounted(el) { void renderMermaidIn(el); },
  updated(el) { void renderMermaidIn(el); },
};
```

- 在 `<script setup>` 中显式 `import { vMermaid }`，模板写 `v-mermaid`；不做全局注册，保持 vue-tsc 可检查。
- `updated` 覆盖 `v-html` 内容变化（换题、换笔记、白板更新）。
- 幂等缓存保证组件因无关状态更新时不会重复渲染。

### 3.4 主题映射与重渲

- `getMermaidTheme()` 读取 `document.documentElement.style.colorScheme`：`light` → `light`，其余 → `dark`。
  - 该值由 `useTheme.applyThemeToRoot` 在应用主题时写入，custom（无 preset）固定为 `dark`。
- `useTheme` 的现有 watcher 在应用主题后调用 `void rerenderMermaidIn()`，强制重渲所有已挂载的图。
- 不使用 mermaid 的 `data-processed` 机制（`startOnLoad: false`，我们完全自己管理生命周期）。

### 3.5 阅读器搜索的已知坑

`MarkdownRenderer.vue` 的 `doSearch()` / `clearFind()` 会执行 `container.innerHTML = renderedHtml.value`：

- 重置后 DOM 中的 Mermaid 占位是**新的**，`WeakMap` 没有记录 → 正常情况会重新渲染。
- 但搜索高亮是同步的，渲染是异步的；必须在 reset 后**显式**调用 `renderMermaidIn(container)`，不能只依赖指令。
- 搜索 `TreeWalker` 增加过滤：拒绝 `[data-mermaid-block]` 内的文本节点，避免把 `<mark>` 注入 SVG、破坏图。
- 关闭搜索时同样 reset + 重渲。

---

## 4. 表面清单（必须全部接线）

| 表面 | 文件 | 渲染入口 | 接线方式 |
|---|---|---|---|
| 阅读器 | `src/components/Reader/MarkdownRenderer.vue` | 独立 MarkdownIt | `installMermaidFence(md)` + `v-mermaid` + 搜索 reset 后重渲 |
| 题干 | `src/components/Quiz/QuestionCard.vue` | `renderQuizMarkdown` | `v-mermaid` |
| 选项 | `src/components/Quiz/OptionCard.vue` | `renderQuizMarkdown` | `v-mermaid` |
| 解析 | `src/components/Quiz/QuizSession.vue` | `renderQuizMarkdown` | `v-mermaid` |
| 诊断总结/下一步 | `src/components/Quiz/DiagnosisReport.vue` | `renderQuizMarkdown` | `v-mermaid`（两处） |
| 盲区卡片 | `src/components/Quiz/DiagnosisReportCard.vue` | `renderQuizMarkdown` | `v-mermaid`（两处） |
| 探索白板 | `src/components/Exploration/ExplorationPanel.vue` | `renderQuizMarkdown` | `v-mermaid` |
| 探索回合 | `src/components/Exploration/ExplorationTurn.vue` | `renderQuizMarkdown` | `v-mermaid`（两处） |
| 探索当前问题 | `src/components/Exploration/ExplorationChat.vue` | `renderQuizMarkdown` | `v-mermaid` |
| 旁支 | `src/components/Exploration/AsideBubble.vue` | `renderQuizMarkdown` | `v-mermaid` |

共用层：`src/utils/markdown.ts` 的 `getMarkdown_it()` 统一安装 fence 规则，因此凡是走 `renderQuizMarkdown` 的表面自动获得占位输出。

> 诊断对话 `DiagnosisChat.vue` 的消息是纯文本（`whitespace-pre-wrap`），不在此列；若未来改为 Markdown，需要另行接线。

---

## 5. 安全

- `html: false` 不变；fence 源码经 `escapeHtml` 后写入 `<template>`。
- Mermaid `securityLevel: 'strict'`：标签内的 HTML 会被 sanitize，点击链接受限制。
- 不使用 `innerHTML = source`；失败源码用 `textContent` 写入 `<code>`。
- 渲染结果 `output.innerHTML = svg` 仅接受 mermaid 自己产出的 SVG（strict 模式）。
- CSP 复核（`src-tauri/tauri.conf.json`）：
  - `script-src 'self'` — 动态 import 同源 chunk，满足。
  - `style-src 'self' 'unsafe-inline'` — mermaid 注入内联 `<style>`，满足。
  - `img-src 'self' data: asset:` — 需要图标/图片时使用 data URI，满足。
  - 无 `unsafe-eval` 需求。
- Vite 浏览器实测：正常图渲染为 SVG、坏图显示 fallback、切换 light 主题后 SVG 重渲，console 无错误。
- Tauri CSP 未在本次环境做端到端实测（需完整构建）；按上述静态核对满足，发布前按 `docs/release-checklist.md` 在桌面端人工确认。

---

## 6. 性能

- 无图页面不加载 mermaid：动态 import 只在首个 `mermaid` block 渲染时触发。
- 多图并行渲染；单图失败不阻塞其他图。
- `WeakMap` 幂等缓存：组件无关更新、重复 `renderMermaidIn` 不重复解析/渲染。
- 主题切换才强制重渲；主题内其它字段（glass、视频进度）不触发重渲。
- 构建时验证 `vendor-mermaid` chunk 体积；如果超过 warning 阈值，仅记录，不因此阻塞功能。

---

## 7. 测试计划

### 7.1 fence 规则（`src/utils/mermaid.test.ts`）

- ` ```mermaid ` 输出 `data-mermaid-block`，源码在 `<template>` 内。
- 源码中的 `<script>` / 引号 / `&` 被转义，输出中不出现可执行标签。
- 非 mermaid 围栏保持原有行为（仍是 `<pre><code>`，语言 class 不变）。
- `renderQuizMarkdown` 也包含 mermaid 占位（验证共用管线）。

### 7.2 渲染工具（同一测试文件，mock `mermaid`）

- 成功：`render` 返回 SVG，写入 `[data-mermaid-output]`，state = `rendered`。
- 失败：`render` reject，fallback 显示错误提示与源码文本，output 为空。
- 幂等：同源码同主题调用两次，`render` 只调用一次。
- 主题：`colorScheme = 'light'` 时 `initialize` 收到 `theme: 'default'`；dark 时为 `'dark'`。
- `securityLevel: 'strict'` 与 `suppressErrorRendering: true` 每次初始化都传入。
- `force` 时同源码也会重渲。

### 7.3 指令 / 组件

- `v-mermaid` 挂载后渲染；`v-html` 更新后重新渲染。
- `MarkdownRenderer`：含 mermaid 的笔记出现 SVG；执行搜索 → 关闭搜索后图仍在（回归 handoff 的已知坑）。
- 搜索不把 `<mark>` 注入 Mermaid block。

### 7.4 门禁

- `npx vitest run`
- `npx vue-tsc --noEmit`
- `npm run lint`
- `npm run build`
- 本次仅前端改动，Rust 门禁不强制，但合并前按仓库惯例跑 `cargo test` / `clippy` / `fmt`（若环境可用）。

---

## 8. 分支与提交计划

| 顺序 | 分支 | 内容 |
|---|---|---|
| 1 | `feat/mermaid-core` | 依赖、`utils/mermaid.ts`、`directives/mermaid.ts`、共享 fence、阅读器接线、样式、单测、本计划 |
| 2 | `feat/mermaid-surfaces` | 出题/诊断/探索表面接线 + 主题重渲 + 回归测试 |
| 3 | `docs/mermaid` | README / TECH_SPEC / CONTEXT 文档同步 |

> 本次实际在 `feat/mermaid-core` 上完成了 core + surfaces + 文档同步；所有改动尚未提交（仓库规则：未显式要求不提交）。

---

## 9. 验收标准

- [x] 阅读器中 `mermaid` 围栏渲染为 SVG；主题切换后颜色跟随。
- [x] 阅读器搜索打开/关闭后图不消失。
- [x] 题干、选项、解析、诊断报告、探索白板/旁支中的 mermaid 均渲染。
- [x] 非法图显示错误提示 + 转义源码，同一篇笔记其它内容正常。
- [x] 无图页面构建产物不把 mermaid 打进首屏 chunk。
- [x] 前端门禁通过（311 tests / vue-tsc / lint / build）；浏览器冒烟验证成功渲染、失败降级、主题重渲。
- [ ] Rust 门禁（本次仅前端改动，环境未构建 Rust；合并前按仓库惯例补跑）。

---

## 10. 风险与缓解

| 风险 | 缓解 |
|---|---|
| mermaid 12 bundle 大 | 动态 import；独立 chunk；只记录体积，不阻塞 |
| jsdom 无 `getBBox` 等布局 API | 单测一律 mock `mermaid`；不在 jsdom 里跑真实渲染 |
| 多图 id 冲突 | 全局递增 `mermaid-<seq>` |
| 异步渲染竞态 | 每 block 记录序号，过期结果丢弃 |
| 搜索破坏 SVG | `TreeWalker` 跳过 Mermaid block；reset 后显式重渲 |
| 失败图污染文档 | `suppressErrorRendering: true`；输出清空；fallback 仅本地 |
| 主题切换后图仍是旧色 | `useTheme` watcher 强制 `rerenderMermaidIn()` |
| CSP 拦截 | 实施后实测；按实际报错最小化调整，不放宽 `script-src` |
| 与设计稿的版本假设偏差 | 采用当前最新 12.2.0；API（initialize/render/theme）与 11.x 一致，已用官方文档核对 |

---

## 11. 与 handoff 摘要的差异

1. **版本**：handoff 未锁版本；本计划采用安装时的最新稳定版 `12.2.0`（MIT）。`mermaid.render` / `initialize` / `securityLevel` / `theme` API 与摘要一致。
2. **不使用 `data-processed`**：摘要提到主题切换清 `data-processed` 重渲；本实现 `startOnLoad: false`，由 `rerenderMermaidIn()` 强制重渲，不需要该属性。
3. **源码载体**：用 `<template data-mermaid-source>` 而不是属性或隐藏 `<pre>`，避免搜索命中隐藏源码。
4. **搜索过滤**：除“reset 后重渲”外，额外让搜索跳过 Mermaid block，防止高亮注入 SVG。
