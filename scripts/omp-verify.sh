#!/usr/bin/env bash
# 一条命令跑完 KnowteQuiz 的本地校验。
# 用法：./scripts/omp-verify.sh          仅前端
#       ./scripts/omp-verify.sh --rust   前端 + Rust
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n\033[1;36m▶ %s\033[0m\n' "$1"; }

step "ESLint";            npm run lint
step "Prettier";          npm run format:check
step "类型检查";          npx vue-tsc --noEmit
step "单元测试";          npm test
step "前端构建";          npm run build

if [ "${1:-}" = "--rust" ] || [ "${WITH_RUST:-0}" = "1" ]; then
  step "cargo fmt";       ( cd src-tauri && cargo fmt --all -- --check )
  step "cargo clippy";    ( cd src-tauri && cargo clippy --all-targets -- -D warnings )
  step "cargo test";      ( cd src-tauri && cargo test )
fi

printf '\n\033[1;32m✅ 全部通过\033[0m\n'
