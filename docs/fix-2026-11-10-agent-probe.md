# Agent configuration probe — 2026-11-10

## Config read-back

- `~/.omo/omo.jsonc`: every `categories.*.model` and `agents.*.model` is `opencode-go/deepseek-v4.1-flash`.
- `~/.omo/agent/settings.json`: `defaultProvider=opencode-go`, `defaultModel=deepseek-v4.1-flash`, `favoriteModels=["opencode-go/deepseek-v4.1-flash"]`.

## Runtime environment

```text
PI_MODEL=deepseek-v4.1-flash
PI_PROVIDER=opencode-go
```

## Probe child

A `deep-low` probe task was spawned and asked only to run
`env | grep -E '^PI_(PROVIDER|MODEL)='` and report it. The child returned:

```text
Provider/model: opencode-go / deepseek-v4.1-flash
PI_MODEL=deepseek-v4.1-flash
PI_PROVIDER=opencode-go
```

No files were modified by the probe child.
