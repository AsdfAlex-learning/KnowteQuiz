# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Tag-driven release workflow that builds macOS (universal), Linux and Windows
  installers and uploads them to a draft GitHub Release.
- Shared `Settings` schema contract check between the Rust models and the
  TypeScript types (`src/test/settings-contract.json`).
- Playwright end-to-end suite for web mode (load, note reading, quiz, mistake
  review), including a deterministic OpenAI-compatible stub.

### Changed

- `src-tauri/src/web_server/` is split into feature modules; `mod.rs` only
  wires the router.
- Removed internal review, handoff and evidence documents from `docs/`.

### Fixed

- HTML → Markdown conversion now separates headings from the following
  paragraph instead of merging them into one line.

## [1.0.0] - TBD

First public release.

- Markdown reading with KaTeX, syntax highlighting, Mermaid and document
  conversion (PDF/DOCX/PPTX/HTML → Markdown).
- Basic and advanced (Socratic diagnosis) quiz modes.
- Error book with SM-2 spaced repetition, search, filters and export.
- Exploration mode: AI-organized knowledge map with per-turn whiteboard.
- Local-first storage with backup/restore and LLM run observability.
- Dual runtime: Tauri desktop app and standalone Axum web server.

[Unreleased]: https://github.com/AsdfAlex-learning/KnowteQuiz/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/AsdfAlex-learning/KnowteQuiz/releases/tag/v1.0.0
