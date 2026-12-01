# Final Web QA — 2026-11-10

Server: `target/debug/knowtequiz --mode=web --port=14333 --data-dir=/tmp/kq-qa-1794303866099`
(all requests used `Host: 127.0.0.1:14333`).

| Check | Observed |
|---|---|
| `GET /api/settings` | 200; `api_key` empty; `x-frame-options: DENY`, `x-content-type-options: nosniff`, CSP includes `frame-ancestors 'none'` and `object-src 'none'` |
| `POST /api/data/backup` with `Origin: https://evil.example` | 403 `Forbidden: unexpected Origin header` |
| Same POST with `Origin: http://127.0.0.1:14333` | 200; backup contains `settings.json`, `exploration/`, `sessions/` |
| `POST /api/data/media?kind=video&file_name=clip.mp4` | 200; saved under `media/` with UUID name |
| `GET /api/data/media` with `Range: bytes=2-5` | 206; `content-range: bytes 2-5/10`; body `2345`; `content-type: video/mp4`; `nosniff` |
| `POST /api/quiz/generate` with a missing note path | SSE `{"event":"error","data":{"message":"Invalid input: No note root configured"}}` (no silent empty stream) |
| `GET /api/quiz/diagnose/missing/report` | 404; read-only lookup |
| `POST /api/quiz/diagnose/missing/report` | 404; generation route requires a real session |
| Restore twice after a newer backup | both responses used the same user backup, not the `pre-restore` snapshot; post-backup media was removed; backup count stayed bounded |

The temporary profile `/tmp/kq-qa-1794303866099` was removed after QA. The earlier
`docs/fix-2026-11-10-webqa-evidence.json` remains the machine-readable security/backup artifact.
