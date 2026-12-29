# Release Checklist

Maintainer checklist for cutting a public release.

## Pre-release

- [ ] `main` is clean and CI is green (frontend, backend, smoke, E2E)
- [ ] `npm run lint` and `npm run format:check` pass
- [ ] `npx vue-tsc --noEmit` passes
- [ ] `npm test` passes
- [ ] `cd src-tauri && cargo fmt --all -- --check` passes
- [ ] `cd src-tauri && cargo clippy --all-targets -- -D warnings` passes
- [ ] `cd src-tauri && cargo test` passes
- [ ] `npm run test:e2e` passes (after `npx playwright install chromium`)
- [ ] `CHANGELOG.md` has an entry for the version
- [ ] Version is identical in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`
- [ ] Manual smoke test below was run for the OS(es) in scope

## Cut the release

Preview versions use a semver prerelease tag (for example `v1.0.0-preview.1`);
stable versions use `vX.Y.Z`.

```bash
git tag v1.0.0-preview.1
git push origin v1.0.0-preview.1
```

The `Release` workflow (`.github/workflows/release.yml`) builds macOS
(universal), Linux and Windows bundles and uploads them to a **draft** GitHub
Release. Tags containing `-` are marked as prereleases. The tag must match
`package.json` or the workflow fails.

- [ ] Draft release contains `.dmg`, `.AppImage`/`.deb`, `.msi`/`.exe` (or the
      formats enabled in `src-tauri/tauri.conf.json`)
- [ ] macOS build is notarized when `APPLE_*` secrets are configured
      (`spctl -a -vvv -t install KnowteQuiz.app`); otherwise the release notes
      say the build is unsigned
- [ ] Windows artifacts are signed if a certificate is configured; otherwise
      note the SmartScreen warning in the release notes
- [ ] Release notes link to `CHANGELOG.md`

## Manual smoke test (desktop)

- [ ] Launch the app; three-pane layout renders
- [ ] Pick a notes folder; the tree populates
- [ ] Open a Markdown note; headings, code blocks and Mermaid render
- [ ] `Ctrl+F` search finds text; TOC opens and jumps
- [ ] Basic quiz: generate → answer → explanation → result
- [ ] Advanced quiz: reasoning → diagnosis follow-up → report → save mistake
- [ ] Error book: review rating updates the count and next-review date
- [ ] Export mistakes as JSON and Markdown
- [ ] Backup now, then restore the latest backup
- [ ] Settings persist across a restart (language, theme, layout)
- [ ] Convert an HTML/DOCX document and open the converted note

## Web mode

- [ ] `npm run web` (or `node start.cjs --web`) serves on `http://localhost:14200`
- [ ] `/api/data/status` and `/api/settings` respond
- [ ] Quiz generation works against the configured LLM endpoint
- [ ] Settings written in the browser persist after a server restart

## Post-release

- [ ] Publish the draft release on GitHub
- [ ] Verify the release page and asset links
- [ ] Announce the release (if applicable)
