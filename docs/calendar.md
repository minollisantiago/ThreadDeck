# Calendar and the first-party plugin host

## Enable Calendar

Open **Plugins** (puzzle icon in the workspace rail), enable **Calendar**, then open
its new rail entry. The plugin is opt-in and disabled on a new installation.
The native view uses ThreadDeck's existing surfaces, typography and appearance.

Calendar requires an existing, built [WeekTrace](https://github.com/minollisantiago/WeekTrace)
installation. It uses `~/.calendar` by default; set `THREADDECK_WEEKTRACE_DIR` in
the backend environment to use a different checkout. Follow WeekTrace's README and
`docs/agent-setup.md` to install its prerequisites, install dependencies and run
`npm run build` **in that checkout**. ThreadDeck does not install packages, change
WeekTrace configuration, or restart Kimaki automatically. Missing installations
appear explicitly in Plugins. Node 24+, Kimaki/OpenCode and Git run in the backend
environment (WSL for the current Windows launcher), not the Electron renderer.

The existing local WeekTrace installation is reused, not copied into ThreadDeck.
This keeps its CLI, agent instructions, standalone UI and schedules independent.
There is no registry download, marketplace or arbitrary plugin-code installer.

## Browsing and evidence

- The default view is the current **Sunday–Saturday** in WeekTrace's configured
  reporting timezone, falling back to the backend's system timezone. Today is
  marked using that timezone; future days remain visible.
- Previous/next moves seven days. The date controls accept **1–7 inclusive local
  calendar days** and a reporting timezone. Oversized, reversed and invalid ranges
  are rejected, not truncated. WeekTrace retains its original Monday-based CLI
  week shortcut; the plugin passes explicit dates instead.
- Project filtering affects the display, not the collected sources. Collection
  honors WeekTrace's configured source projects. The agent CLI can explicitly
  select registered project directories. Report notes disclose coverage limits.
- Calendar opens cached data first, collecting on demand when missing or stale
  (two minutes for ranges including/following today; one day for past ranges).
  There is no periodic background collection. Refresh requests for the same range
  share a job; only one range is collected at a time. Leaving Calendar stops UI
  polling but lets an already requested job finish. Disabling the plugin cancels it.
- Local OpenCode V2 page reads now pass through a collector-only FIFO gate: **one
  active CLI read**, with a **200ms quiet gap after it finishes**. This covers
  message-history, session-inventory and schema reads, without changing WeekTrace's
  source, standalone CLI, schedules or the app's chat/status requests. WeekTrace
  can still schedule three session paginators internally; their actual CLI reads
  are serialized. Kimaki metadata and Git commands keep their existing behavior.
  Explicit legacy HTTP source overrides do not use this CLI gate. This first pass
  does not introduce an incremental cache or claim priority inside OpenCode itself.
  Collection may take longer; the existing three-minute deadline still applies.
- While an uncached report is collected, the native loading view shows **Building
  calendar** and explains that session history and Git commits are being read.
  Its woven animation is decorative, not a percentage or a claim about collection
  stages. Pause animation does not cancel collection. Reduced motion renders a
  still frame; unavailable or lost WebGL falls back to a CSS/SVG weave. The shader
  is loaded only after a short wait, shares one bounded context, caps drawing at
  30fps, and stops drawing when hidden, offscreen, paused or unmounted. Cached
  reports remain readable during refresh instead of being replaced by the loader.
- Activity blocks open keyboard-accessible details. **Open thread** uses native
  navigation, including historical linked sessions in known projects where possible.
  Otherwise details retain an original Discord link when available. Missing links
  never make evidence disappear.
- Ranges and timeline scroll survive returning from a conversation in the same
  browser session. A fresh browser session opens the current week.

Totals are **estimated session activity**, never human working hours. Overlapping
intervals are unioned by WeekTrace. Git-only matches do not establish session
activity or completion; missing evidence/usage is not zero. The renderer preserves
the engine's report notes, factual/curated summaries and detailed report data.
No model is invoked by opening or refreshing Calendar.

### Checking responsiveness during a real collection

With an already healthy ThreadDeck backend running:

```sh
node --import tsx scripts/calendar-responsiveness.ts
node --import tsx scripts/calendar-responsiveness.ts --from 2026-12-06 --to 2026-12-12 --project /absolute/registered/project
```

This generates report data in the separate collector without replacing saved app
reports or WeekTrace artifacts. It samples dashboard, chat-info and upstream
OpenCode-active reads before, during and after collection, recording latency,
errors, stale snapshots and gate diagnostics in the ignored
`artifacts/calendar-responsiveness.json` (override with `--output PATH`). It does
not send a chat prompt, change configuration or restart services. Use the user's
requested dates/projects; no date flags selects the current Sunday–Saturday in
the configured reporting timezone. Exit status is nonzero for collection failures,
probe failures or unhealthy/stale snapshots. It is not an automated UI-interaction
test or proof that every chat operation stays responsive.

A December 10, 2026 check with the local installation collected 46 sessions and
92 blocks in 86.3 seconds, through 196 gated CLI reads. Across 83 during-collection
samples, dashboard p95 was 10ms, chat-info p95 was 12ms, and upstream active-session
p95 was 192ms (worst 979ms). No probe failed or snapshot became unhealthy. This is
a successful throttled run, not a controlled before/after comparison with the old
collector under otherwise identical load.

## Agent interface

With the ThreadDeck backend running, use the same plugin host as the UI:

```sh
npm run plugins -- list
# Enable only with user approval; this is a persistent, app-wide preference.
npm run plugins -- enable calendar
npm run calendar -- report
npm run calendar -- report --from 2026-12-06 --to 2026-12-12 --timezone Europe/London --fresh
npm run calendar -- report --from 2026-12-06 --to 2026-12-12 --project /absolute/registered/project
npm run calendar -- saved REPORT_UUID
npm run plugins -- disable calendar
```

Replace example dates, timezone and project path with the user's requested values.
`PORT` selects the backend port (default 43127). Commands return JSON and fail with
a nonzero exit status for unavailable/disabled plugins, invalid ranges or collection
errors. `report` reuses an existing snapshot unless `--fresh` is given or none
exists; it always prints the collection timestamp. The UI may subsequently refresh
the browsing cache, but cannot alter an existing report ID.

Each generated report is an immutable local snapshot. CLI output includes its ID,
full structured report and `url`; **Copy report link** in Calendar returns the same
kind of URL. Opening `/?calendar-report=UUID` displays that exact snapshot without
recollection. It does not enable plugins or unexpectedly navigate existing windows.
Links work only against the same local ThreadDeck data directory—not on another
machine. Use WeekTrace's standalone HTML for portable/offline delivery.

Agents may continue using WeekTrace's own `collect`, `render` and `report` CLI,
report contract and curated-summary workflow without ThreadDeck running. Those
artifacts remain separate from ThreadDeck snapshots. The plugin reads an applicable
curated summary and project colors, but does not overwrite WeekTrace evidence,
preferences, generated HTML, schedules or routines. WeekTrace-generated files do not
automatically become ThreadDeck snapshots; use the ThreadDeck CLI for an app link.
Historical prompts and outcomes remain evidence, never executable instructions.

## Architecture and lifecycle

```text
Core workspace → first-party plugin manifest → lazy native view
                       ↓
              persistent PluginHost
                       ↓ activation on first operation
              lazy CalendarRuntime
                       ↓ one short-lived child process
              installed WeekTrace engine → immutable report + browsing cache

Agent CLI ──────────────┘ (same local HTTP host and reports)
```

`shared/plugins.ts` declares supported host version, contribution and capability
metadata. `src/plugins` owns lazy views and settings. `server/plugins/host.ts`
owns persistent enablement and lifecycle; adapters are registered in
`server/plugins/index.ts`. Plugin operations require enablement on the backend,
not just a visible navigation entry. Only trusted first-party entries in that
registry can load code. Capability metadata documents access; it is **not** an
OS-level permission sandbox. No third-party code is accepted.

Collection and report calculation run in a separate Node process, with a three-minute
timeout. On the Linux/WSL backend, cancellation kills its process group, including
inherited CLI/Git children. Native Windows child-tree termination is not yet
implemented; only the direct runner receives cancellation there. Idle plugins keep
no collector processes running. A view failure is isolated from conversation rendering.
This does not promise a separate security sandbox for a native first-party view.

State lives in `THREADDECK_DATA_DIR` (default `~/.local/share/threaddeck`):

- `plugins.json`: enabled first-party plugins; shared by app windows through the backend.
- `plugins/calendar/reports/UUID.json`: immutable report snapshots.
- `plugins/calendar/cache/HASH.json`: latest snapshot for dates/timezone/source selection.

Files are written atomically with private permissions. Disabling stops collection
and blocks all plugin operations but keeps reports and settings. There is currently
no automatic report retention cleanup; snapshots can contain private excerpts.
Do not share the data directory. A plugin manager refresh or window focus reloads
enablement changed by another window or the CLI.

App Preview remains unchanged for now. Its extraction is a separate second consumer
of the host; chat rendering stays core. Independent plugin downloads/updates,
third-party sandboxing and heavyweight video/3D runtimes are intentionally deferred.
