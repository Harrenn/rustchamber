# AGY bridge contract (for packagers)

RustChamber's native Squad/Goal engine reaches the local Antigravity CLI
through the same bridge OpenChamber Custom ships. This document is the
contract a RustChamber package must satisfy so AGY roles work in the
field **without the OpenChamber Custom app running** (the bridge is a
standalone bun script + the system `agy` CLI; no app runtime, server, or
profile is involved).

## Bundle layout (either location, first hit wins)

1. `$RCHAMBER_AGY_BRIDGE_DIR` (explicit override), else
2. `~/Applications/OpenChamber Custom.app/Contents/Resources/custom-agy/`

The directory must contain:

- `bun` — executable bun binary (the Custom bundle ships one; a packager
  may instead ship any compatible bun ≥ the version Custom bundles).
- `bridge.mjs` — the bridge entrypoint (Custom's, unmodified):
  reads one JSON request on stdin, runs the AGY plugin tool with
  `sandbox: true`, prints one JSON line on stdout.

Packager note: bundling a private copy of `bun` + `bridge.mjs` +
`plugin.mjs` inside the RustChamber app bundle and pointing
`RCHAMBER_AGY_BRIDGE_DIR` at it is the supported standalone option; the
installed-Custom location is a development fallback.

## AGY CLI

- Binary resolution order: `$RCHAMBER_AGY_BIN`, else first executable
  `agy` on `PATH` (the staged package puts its bundled `bin/` first —
  required, since the profile `HOME` has no `~/.local/bin/agy`), else
  `~/.local/bin/agy`. Absence is a hard error, never a silent fallback
  to another model. The resolved binary's directory is prepended to the
  pinned subprocess `PATH` so the bridge plugin finds the same CLI.
- Subcommands used: `agy models` (tab-separated `id<TAB>label` lines)
  for catalog validation, cached 60 s. `agy usage` is not called by
  RustChamber.
- The user must be signed in to AGY; catalog/bridge failures surface
  their error codes to the user.

## Wire protocol

Request (single JSON object on stdin, then EOF):

```json
{"directory": "...", "model": "gemini-helium-xhigh", "prompt": "...", "timeout": 600000}
```

- `model` is the AGY model id **without** the `agy/` prefix.
- `timeout` is in **milliseconds**: 0 (unlimited) worker / 600000 review by default. The patched plugin passes `--print-timeout 0s` without a host timer for unlimited calls and uses `--no-server` for worker isolation.
  (Custom `runtime.ts` parity). Sending seconds makes the plugin host
  timer fire instantly with `{"error":"TIMEOUT"}` (verified live).
- Prompt cap: 100 000 bytes (enforced before dispatch).

Response (single JSON object on stdout):

- Success: `{"text": "..."}` — non-empty after trim, ≤ 256 KiB.
- Failure: `{"error": "CODE"}` where CODE matches `^[A-Z_]+$`.
- Anything else is malformed and rejected.

## Execution rules (enforced by RustChamber `AgyWorker`)

- Spawn: `<bridge_dir>/bun bridge.mjs`, cwd = bridge dir,
  `kill_on_drop`, stdout capped at 256 KiB, stderr captured (truncated
  into errors).
- Environment pinned to exactly `HOME`, `PATH`
  (`<agy-bin-dir>:~/.local/bin:/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin`),
  `LANG=en_US.UTF-8`, `TMPDIR`. No app secrets reach the subprocess.
- Consent cache keys are `(directory, scope, review)` with scope
  `squad:{preset}:{run-uuid}` per squad run and
  `goal:{sessionId}:{goalId}` per logical goal (Custom parity), so
  grants never cross projects, squad runs, or goals. The cache is
  in-memory only (process lifetime), max 128 entries.
- Concurrency: at most 2 concurrent bridge calls (semaphore).
- Consent: before **every** dispatch (planner, workers, reviewer, goal
  auditor) a native macOS approval dialog (`osascript`, 90 s give-up,
  default Cancel) keyed by (directory, scope, review). Declining or a
  failed dialog aborts the call before spawn/quota spend. This is the
  `NativeDialogApproval` gate; packagers must not replace it with an
  auto-approve default.
- Review/audit calls run with `directory` = a fresh empty temp dir
  (`rchamber-agy-review-<uuid>`), deleted afterwards.
- Cancellation: cancelling a squad run kills in-flight bridge children
  promptly.

## Model ids (AGY Swarm preset)

| Role | Model |
|---|---|
| Explorer | `agy/gemini-helium-low` |
| Planner | `agy/gemini-4-neon-xhigh` (limit 1) |
| Implementer | `agy/gemini-helium-xhigh` |
| Reviewer | `agy/gemini-4-neon-high` (max 2 rework rounds) |
| Goal auditor | `agy/gemini-4-neon-xhigh` |

Every id is validated against the live `agy models` catalog before
dispatch; unknown ids fail with `Unknown AGY model` and no quota spend.

## Live event extension

Before signing, run `bash packaging/custom-agy/enable.sh <fresh-custom-agy-directory>` on the compatible bundled plugin. This adds `--output-format stream-json` to the existing guarded invocation. Run `bun packaging/custom-agy/live.test.mjs` for the offline decoder fixture. The original stdout result contract stays intact. Each optional stderr line prefixed `RCH_EVENT ` contains a JSON string. The reader drains both pipes concurrently. Legacy bridges still return final results without live steps.

Only public `agent_response` deltas, tool names, selected path fields, recognized command prefixes, test counts, exit codes, durations and reported token totals appear. Raw arguments, process stderr, tool outputs and reasoning are excluded. The display uses a bounded rolling text window. A missing, interrupted or unsuccessful terminal result cannot count as a successful answer. See https://antigravity.google/docs/cli/headless/ for event fields.
