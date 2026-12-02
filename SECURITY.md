# Security Policy

## Supported versions

Only the latest release (and `main`) receives security fixes.

## Reporting a vulnerability

Please **do not open a public issue** for a vulnerability. Use GitHub's private
reporting:

1. Open the repository's **Security** tab.
2. Click **Report a vulnerability** (GitHub Security Advisories).

If private reporting is unavailable, open a minimal issue asking for a private
contact channel without disclosing details.

We aim to acknowledge reports within 7 days and to publish a fix plus an
advisory once a patch is available.

## Scope

KnowteQuiz is a local-first desktop app with an optional localhost web server.
Reports in these areas are especially useful:

- **Web server (web mode)**: `src-tauri/src/web_server/` — loopback binding,
  `Host`/`Origin` guards, CORS allow-list, CSP headers, path scoping for note
  reads, media serving, SSE endpoints.
- **Local data**: settings and API keys stored under the app data directory,
  JSONL stores, backup/restore paths, media cleanup.
- **Desktop shell**: Tauri capabilities (`src-tauri/capabilities/`), asset
  protocol scope, CSP in `src-tauri/tauri.conf.json`.
- **Markdown rendering**: XSS through rendered notes, quiz content or
  diagnosis output (the pipeline disables raw HTML; report bypasses).
- **LLM I/O**: prompt/response recording under `debug/`, endpoint handling and
  credential redaction.

## Known design boundaries

- The web server binds to `127.0.0.1` only and is not an internet-facing
  service. Requests with a non-loopback `Host`/`Origin` are rejected.
- API keys are stored in `settings.json` in the app data directory. Protect the
  data directory with OS file permissions; a future release may move keys to
  the OS keychain.
- Prompt/response recording (`llm.record_llm_io`, default on) writes note
  content locally. It can be disabled in settings.
