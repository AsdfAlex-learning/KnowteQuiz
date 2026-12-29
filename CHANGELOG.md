# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.0.0-preview.1] - 2026-12-29

First public preview release.

### Added

- Tag-driven release workflow that builds macOS (universal), Linux and Windows
  installers and uploads them to a draft GitHub Release.
- Shared `Settings` schema contract check between the Rust models and the
  TypeScript types (`src/test/settings-contract.json`).
- Playwright end-to-end suite for web mode (load, note reading, quiz, mistake
  review), including a deterministic OpenAI-compatible stub.
- Interactive exploration whiteboard: typed `markdown` and declarative `viz`
  blocks (`function_plot` with parameter sliders, `stepper`) rendered by
  trusted frontend widgets; optional whiteboard blocks in diagnosis replies.
  `settings.whiteboard.detail` (`concise` / `standard` / `detailed`) gates viz
  blocks and token headroom; Markdown export degrades viz blocks while the
  hidden session appendix keeps the full spec.
- In-app prompt template editor: view/edit the built-in `default`, `creative`
  and `strict` sets (quiz, initial diagnosis, follow-up diagnosis, report) and
  add custom sets persisted in `prompt_templates.json`.
- Explicit `--lan` flag for web mode: binds all interfaces, widens Host/Origin
  guards to private-network IPs and same-origin HTTP requests (DNS rebinding
  and cross-site writes stay blocked), and prints LAN URLs with a no-auth
  warning.
- Settings model picker: after fetching models the field becomes a select
  dropdown with a “custom model” text option.
- Quiz scope picker: choose one or more note headings (or type custom
  knowledge points) to focus generated questions on. Heading candidates are
  cleaned (numbering/markup stripped, H1 title skipped when H2-H4 exist) and
  shown for confirmation; a learner-triggered AI extraction pass can replace
  them from the note body with optional instructions, while manual topics stay
  available as fallback.
- Quiz reasoning space: explain why an option was chosen in any mode; in basic
  mode the learner can then hand that explanation to AI for diagnosis.
- Quiz question navigation: jump back to answered questions, restoring the
  submitted answer, explanation, reasoning and any stored diagnosis report.
- Manual “Save to Mistake Book” for any answered question (choice or short,
  correct or wrong) during the quiz, from the diagnosis report, and in the
  result review.

### Changed

- `src-tauri/src/web_server/` is split into feature modules; `mod.rs` only
  wires the router.
- Removed internal review, handoff and evidence documents from `docs/`.
- Replaced the omp PR review workflow with a standalone OpenCode headless
  review workflow (`.github/workflows/opencode-review.yml`), keeping CI
  (`.github/workflows/ci.yml`) and tag-driven CD
  (`.github/workflows/release.yml`) as separate workflows. Removed the
  agent-specific `scripts/omp-verify.sh`; local checks use the standard npm and
  cargo commands documented in `CONTRIBUTING.md`.
- Rewrote built-in prompts (quiz, diagnosis, report, exploration) in plain
  spoken-style language, and added a teaching chain: start from the original
  problem → why it is needed → what it is → an example → how to use it, rather
  than opening with a bare definition or abbreviation.
- Exploration knowledge maps now start from the original problem, forbid
  jargon as root concepts, and constrain summary/snippet length to reduce
  generation time.
- Turn context now includes the pending `current_question` plus concept
  summaries/prerequisites, so feedback is judged against the current question
  and no longer reuses stale numbers/examples from earlier turns.
- `exploration_repair` preserves optional fields such as `whiteboard_blocks`
  and `hint` instead of dropping them.
- First exploration question may probe the learner's existing understanding
  of the concrete problem (not a numeric self-rating); later turns adapt depth
  to the learner's answers.

### Fixed

- HTML → Markdown conversion now separates headings from the following
  paragraph instead of merging them into one line.
- Model fetch results were exposed only through a `<datalist>`, which some
  webviews do not show as a dropdown; they are now a real selectable list.
- Exploration feedback could reference the previous question or stale numbers
  because the current question was missing from the turn context.
- JSON repair retries dropped previously generated interactive whiteboard
  blocks.

## [1.0.0] - TBD

First public release.

- Markdown reading with KaTeX, syntax highlighting, Mermaid and document
  conversion (PDF/DOCX/PPTX/HTML → Markdown).
- Basic and advanced (Socratic diagnosis) quiz modes.
- Error book with SM-2 spaced repetition, search, filters and export.
- Exploration mode: AI-organized knowledge map with per-turn whiteboard.
- Local-first storage with backup/restore and LLM run observability.
- Dual runtime: Tauri desktop app and standalone Axum web server.

[Unreleased]: https://github.com/AsdfAlex-learning/KnowteQuiz/compare/v1.0.0-preview.1...HEAD
[1.0.0-preview.1]: https://github.com/AsdfAlex-learning/KnowteQuiz/releases/tag/v1.0.0-preview.1
[1.0.0]: https://github.com/AsdfAlex-learning/KnowteQuiz/releases/tag/v1.0.0
