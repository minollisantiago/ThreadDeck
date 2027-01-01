# ThreadDeck Rust client

Native Rust/Rune rebuild of ThreadDeck, developed on a separate branch while
Electron stays untouched. Functional and visual parity come before replacement;
see [CLIENT-PARITY.md](CLIENT-PARITY.md) for the complete delivery backlog.

This separate Rust application uses the already-running ThreadDeck backend and
Kimaki bridge for history, sending, queueing and attachments. It does not
start/stop services, read Kimaki credentials or replace the Electron client.
Unresolved outgoing operations are journaled locally to prevent accidental
resubmission after a restart. Ordinary drafts now persist privately with atomic
revision checks, caret/selection and attachment metadata. Restored attachments
require reattaching before sending, matching Electron's safe restart behavior. The pinned
framework is pre-release. Offline demo/stress modes never send requests.

Drop files on the composer or paste a clipboard image while editing to stage
attachments. All three entry points (picker, drop, paste) share the ten-file,
10 MiB-per-file limit, background uploads and originating-thread draft. Image
bytes upload directly from memory; no temporary screenshot files are written.
Ordinary text paste retains native selection/undo behavior. Staging never sends.

Conversation find selects matching published message rows, reports position among
loaded matches, and supports Next/Enter and Previous/Shift+Enter. Previous can
page backward through older history with the same 20-page safety bound. Counts
explicitly describe loaded rows, not the entire backend search index.

Pin a conversation from its header to keep it in Active even when idle. Pins
persist across restarts, sync when a window regains focus and update one thread
under an OS lock so another window's pins are not overwritten.

Each project/channel has its own **10-pin budget**. The warning refuses an
eleventh pin in that project without restricting other projects. The disk update
counts that project's thread IDs under the same OS lock, and pinning waits for
project membership to be available rather than guessing a missing thread's channel.
Legacy saved flags are retained; each project's newest ten non-Later pins keep
otherwise-idle sessions in Active. Threads saved for Later also appear in Active
while live status confirms work is running. They stay saved in Later throughout.
All keeps its independent 30-session budget per project. Finder/history are unchanged.

Open a thread in a separate native window from its header. Each window has its
own retained GPU tree, polling, reading position, editor and focus; opening an
already-open thread refocuses that window. Drafts are flushed before opening and
shared through revision checks, never by silently replacing another editor.
Detached windows omit the workspace rail and use Ctrl+K to find another thread.
Closing one window leaves the others intact.

Text/file previews show virtualized source line numbers and an acknowledged
Copy preview action. Copy preserves source text and blank lines, never the line
number gutter; truncated previews explicitly say that only the visible prefix is
copied. HTML files still open as inert source until isolated rendering is added.

## Conversation management

Right-click a thread and choose **Delete thread…**, or use the red trash button
in its header. Check the title and child session count before confirming. The
shared main-branch server exports the transcript before removing the OpenCode
session and its children. Discord messages stay. Close other windows displaying
the same thread and resolve any pending work or protections first.

Choose **Threads → Manage** with the updated main-branch ThreadDeck server and
Kimaki bridge. Browse the full inventory, select conversations to hide, keep or
restore, and choose a project for bulk removal. **Retention settings** defaults
to hiding after 30 days. To remove hidden OpenCode histories after 60 days of
inactivity, select a single project, type DELETE and enable automatic deletion.
The server shares these decisions with Electron; **Save hide only** disables
automatic removal. Exports lists server-side transcript files and recovery actions.
Discord messages remain, and importing a transcript may require Kimaki relinking.

## Catch Up

The native Pending review workspace follows Electron's project grouping, latest
published You/Agent excerpts, status badges, separate summary tab and retry/stale
states. It lazily caches up to 128 versioned previews and never invokes an agent.
Read and reviewed timestamps persist independently: opening the summary only
acknowledges its badge; a thread is read only when fresh published responses are
visible in a focused, tail-following conversation, outside previews/editors/menus.
The review batch survives opening threads and returning to its tab.

## Run (WSL/Linux)

Keep the normal ThreadDeck backend running, then:

```sh
cd prototypes/rune
bash run.sh
```

Requires a Rust toolchain, C linker and working X11/Wayland display (WSLg works).
On Ubuntu, X11 additionally needs `libxkbcommon-x11-0` (and `libxcb-xkb1`). The
launcher falls back to X11 when WSLg exports a missing Wayland socket.
Builds use two jobs and no debug symbols to limit memory. If your backend uses a
different port, set `THREADDECK_RUNE_PORT`; the host is always `127.0.0.1` and
redirects are disabled. No npm installation is needed in this worktree.

`run.sh` defaults to the optimized `preview` profile (opt-level 2, no LTO).
Use `THREADDECK_RUNE_PROFILE=dev bash run.sh` for fast development builds, not
comparative performance measurements.

Offline fixture / automatic replay (never fetches private conversations):

```sh
bash run.sh --demo
bash run.sh --demo --replay
bash run.sh --demo --replay --fps 20 --at 7 --snap demo.png
```

## Native Windows GPU build (from WSL)

```sh
node prototypes/rune/run-windows.mjs --replay
```

Run that command from the repository root. It cross-compiles a **native Windows
x64 executable** and copies it to `%LOCALAPPDATA%\ThreadDeckRunePrototype`, separate
from Electron's runtime. Windows Rust, Visual Studio, administrator access and
graphics-driver changes are not required. The existing WSL backend stays in place.
Add `--demo` to avoid backend requests entirely. The Windows localhost path to the
existing backend was verified with 11 projects before building.

Prerequisite: `~/.cargo/bin/rustup target add x86_64-pc-windows-gnu`.
`build-windows.sh` downloads the pinned
[LLVM-MinGW 20261202 Linux-hosted UCRT toolchain](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261202)
into `~/.cache/threaddeck-rune` (or `$XDG_CACHE_HOME/threaddeck-rune`), verifies its
published SHA-256, and uses it only for this build. It does not modify shell
profiles or system packages. It retains two build jobs and the optimized preview
profile. The required compiler runtime DLLs are copied beside the executable.
Rust's GNU target requests `libgcc`/`libgcc_eh`; the explicit `windows-link.sh`
adapter maps those to LLVM's compiler builtins and libunwind. A minimal native
Windows probe verified executable startup, threads and Rust panic unwinding with
this mapping before rebuilding the application. The launcher inspects PE imports
and copies only compiler runtime DLLs actually required by the executable.

The Windows Rune renderer uses **D3D12**, not WSL's Vulkan stack. The launcher
passes `--require-hardware`: an actual CPU/software adapter causes exit code 2
instead of silently accepting WARP/llvmpipe for a speed comparison. The renderer
footer reports the adapter **actually used by Rune's frame compositor**. An
optional `THREADDECK_RUNE_GPU_REPORT` path writes the same adapter metadata as
JSON when the GPU device is first observed (and on device replacement); the
launcher places this at `%LOCALAPPDATA%\ThreadDeckRunePrototype\gpu-report.json`.
The report contains a PID so an older result is distinguishable from this launch.
The existence of a discrete GPU in Device Manager alone is not verification.
Close the **Windows prototype** before rebuilding/replacing its executable; the
launcher never terminates an existing Windows app to overwrite locked files.

### Chat parity: conversation header

See [CHAT-PARITY.md](CHAT-PARITY.md) for the checked first-pass inventory and
remaining source/native differences, including unported advanced workflows.

The native conversation header now uses the Electron header's 24-point gutters,
18-point vertical padding, project `#` badge, truncated 14-point title and compact
status/link actions. Status comes from inventory metadata, not message polling;
disconnected/stale snapshots and expired metadata display **Unknown**. Discord
link buttons require valid guild and thread IDs. Clipboard and URL-launch errors
are surfaced, and callbacks from a previous thread cannot update the new thread.
The transcript, history tools and composer retain their existing prototype UI
until their respective parity passes. Native regression fixtures verify the
header, stale metadata and missing-guild fallback without real agent prompts.

### Chat parity: transcript layout

Published messages use an 800-point content column (plus 24-point minimum
gutters), a 32-point avatar rail and 16-point column gap. Continuations from the
same author ID share metadata without merging their individually virtualized
message-ID rows. Bot-published local prompts start separate **You** groups and
strip only the exact local-operator header; queued prompts keep their label.
Other human authors never borrow the selected Discord profile. Metadata includes
local-time timestamps, full-date tooltips, edited markers and verified Working
labels. Hush uses the approved silhouette and source-derived 4.6-second pupil/
tilt sequences. Rune drives the transforms directly; Reduced Motion holds the
calm pose. Native keyboard selection, history reveal and pagination remain intact.

### Chat parity: Markdown and copy actions

Body text uses Electron's 14/25.9 typography and muted ink, with matching heading
sizes, code-card radius/gutters, table cells and accent quote rules. Rune retains
native syntax highlighting, horizontal code/table scrolling and selectable
streaming text. Code/diff fences and completed assistant responses have copy
controls with acknowledged success/failure feedback. Only HTTP(S) links may open;
known guild/thread references navigate inside the client. Native syntax colors,
quote fill/margins and platform font rasterization are not pixel-identical to the
renderer. Published-copy serialization also includes nested text, separators and
embed fields without copying UI labels or invoking Discord actions.

### Chat parity: attachment cards and previews

File cards show name, exact size, native Preview, Download and Open attachment actions.
Download uses a native Save dialog, caps responses at 50 MiB and writes only a
new filename. It never overwrites an existing destination or executes the file.
Cancellation performs no download; completion/failure is visible in the composer.
Visible image cards load on demand from the existing attachment route, with one
thumbnail download at a time, a 10 MiB response cap and at most 32 thumbnails per
thread. Switching threads clears the cache. Loading/failed/over-limit images have
explicit fallbacks. Enlarged image/text previews use a modal with Escape and
focus restoration; HTML is displayed only as text, never executed. Rich Discord
embeds, accent containers, separators and unsupported-interaction fallbacks now
render natively. Image previews use only Discord's cached external-image hosts,
never original website images. Nested content has depth/count limits. Audio
controls remain unported.

With the `agent-buttons` bridge capability, Kimaki's `kimaki buttons` choices
are native keyboard-accessible buttons. Each click submits the original message
and action IDs, locks sibling options, and waits for acknowledgement and the
published edit. Stale conversations cannot submit. Other Discord interactions
and older bridges retain the Discord link.

### Chat parity: compact composer

The composer uses the source's 930-point maximum width, 34-point gutters,
15-point box radius, 13/23.4 input type and 34-point icon actions. It grows from
62 to 180 points, then scrolls internally. Staged files stay inside the box and
outgoing delivery receipts now appear as **You** messages in the transcript.
Send and explicit Queue remain separate native actions with their existing
keyboard shortcuts. Expand / Back to chat and Ctrl P, P switch to a full-pane
native editor without losing the draft, caret or measured reading position.
Outgoing prompts use native Markdown rendering. Model/thinking controls and
confirmed Stop are capability-gated. Model changes use journaled session-control
requests and never consume an unrelated prompt draft or interrupt an agent.
The command/skill picker searches names/descriptions, supports keyboard selection,
and preserves composed arguments when inserting a command. Explicit spellings
disambiguate commands that shadow skills or model controls. Skill queueing is
blocked; invocations use the real command/skill kind rather than prompt text.
Automatic inline slash-popup activation remains tracked separately. Delivery journaling, duplicate-send
blocking and restore-without-resend behavior are unchanged.

### Chat parity: conversation states

Empty, loading, unavailable and stale-history states are distinct. Reconnect
retries existing backend reads without restarting services. Stale/unavailable
history disables both pointer and keyboard submission while preserving drafts.
Conversation find is opened from the header or Ctrl+F rather than permanently
occupying the transcript; history-result navigation still opens it automatically.
Jump to latest floats above the reading area without resizing it. Thread switches
and history prepends preserve a measured message-ID/sub-row anchor. The in-memory
reading cache retains up to eight threads, at most 5,000 rows/16 MiB accounted
content per saved thread and 32 MiB total. Evicted threads reopen at latest; cached
threads reconcile before sending is enabled. Tail-follow and indexed-message
navigation remain intact. Reading positions are not persisted across app restarts.

### Desktop / Start menu shortcut

Open **ThreadDeck Rust** from the Windows desktop or Start menu. The
shortcut launches the installed native executable directly with
`--require-hardware`, the prototype working directory and the ThreadDeck icon;
no terminal, WSL command or rebuild is needed. Normal ThreadDeck's backend must
already be running. The shortcut does not start/restart services or Electron.

`run-windows.mjs` refreshes these current-user shortcuts after deployment. To
point them at an existing build without building or opening another window:

```sh
node prototypes/rune/install-shortcut.mjs
# Or select an installed build explicitly:
node prototypes/rune/install-shortcut.mjs --exe ThreadDeck-Rune-Animated-786dcd8c.exe
```

Without `--exe`, the installer selects the most recently modified installed
GPU/UI/Style/Animated build, excluding verification executables. It verifies
saved shortcut targets/arguments and refuses to overwrite unrelated shortcuts
with the same name. The normal **ThreadDeck** shortcut is untouched.

Normal Linux launches remain available through `run.sh`; they do not require
hardware unless you explicitly pass `--require-hardware`.

## Streaming and polish experiment

### Thread search / fuzzy finder

- **Ctrl+K** (Command+K on macOS) focuses the search field and shows recent linked
  threads across all loaded projects. Typing also activates global search.
- Searches **thread titles and project names**, case-insensitively. Substring
  matches rank first; ordered-subsequence matches follow, using the same policy
  as Electron's `shared/search.ts`. For example, `swp` matches **Search worker
  performance** in the offline fixture. This is not edit-distance typo correction.
- **↑/↓** select, **Enter** opens the selected conversation, **Escape** clears
  search and restores project browsing. Results can also be clicked. Opening a
  result switches to its project and keeps the normal live reader/composer.
- Empty search shows recent threads. Results are capped at **100**, with the full
  match count shown; ties prefer recently updated threads. No-result queries show
  an explicit empty state.
- The input is a native editable combobox with a labeled listbox, active-result
  relationship, selected states and keyboard focus rings. Native text selection,
  copy/paste and IME behavior remain in Rune's text-edit primitive.
- Lowercased label data is indexed when inventory loads/refreshes. Ranking runs
  only on query changes, Ctrl+K or inventory refresh—not streaming frames.
  No model requests, new search daemon, database, or changes to Electron/backend.
- Title-mode scope is the linked-thread inventory returned by the existing
  snapshot. Refresh projects reloads that inventory. History mode below reuses
  the existing full-text history index instead.

Offline keyboard walkthrough (fuzzy title, cross-project selection, Unicode):

```sh
bash run.sh --demo --fps 20 --at 3.2 \
  --script scripts/finder-interaction.json --snap finder.png
```

Verified on the **native Windows RTX/D3D12** build: Ctrl+K focus, case-insensitive
subsequence matching, substring ranking, project-name matching, empty results,
Escape, arrow/Enter cross-project opening, and `CAFÉ` → `Café`. A separate live
check searched the actual current thread title and opened its conversation with
incremental polling; temporary private captures were removed afterward.

### Full-text history search

- Choose **History** or press **Ctrl+Shift+K**. This searches published message
  text and conversation metadata through the existing `/api/search` endpoint,
  using the same index and query semantics as Electron. No second index, search
  service, bot restart or product-source changes are introduced.
- Queries are debounced by **120 ms**, run off the UI thread and carry revision
  tags. Old responses cannot replace newer results or reopen a closed search.
- Results include an excerpt (expanded for the selected result), indexed-count
  and indexing status. Indexing/errors retry after 3 seconds; failures and empty
  results are explicit. **↑/↓, Enter, Escape** work in both search modes.
- Opening a result resolves its known thread/project without guessing between
  ambiguous projects. Unavailable projects show an error rather than creating or
  registering anything.
- **Opening a result locates a matching published message**, paging backwards
  automatically (up to 20 pages per Find action), then revealing/highlighting its
  stable message-ID row. **Find in conversation** repeats this with arbitrary
  words. Clear cancels; Find again continues from already loaded history.
- The existing index returns **thread-level hits, not source message IDs**, and
  includes agent text that may never have been published to Discord. The native
  resolver finds the latest published message containing **all query words**,
  case-insensitively; it does not claim source-ID exactness, phrase/FTS parity or
  that every indexed hit has a corresponding Discord message. Metadata-only and
  unpublished matches show a clear not-found state rather than guessing.

Offline fixture: `quiet lagoon` matches excerpt text that is absent from titles.

```sh
bash run.sh --demo --fps 20 --at 1.5 \
  --script scripts/history-interaction.json --snap history.png
```

### Earlier messages and virtualized conversations

- **Load earlier** requests the existing `/messages?before=...` API, one page at a
  time. It does not reset the live-change cursor or repeatedly fetch all history.
  Page failures can be retried; stale history is visibly labeled.
- Pages merge by message ID without overwriting newer live edits or resurrecting
  deletions observed while a page was in flight. Thread-generation tags discard
  responses from a previously selected conversation.
- Rune's **variable-height `virtual_rows` growth stack** constructs only mounted
  message rows. Stable message-ID keys preserve the reader's anchor when an older
  page is prepended. Code blocks, tables, text selection and per-message copying
  continue to use native components; copy handlers resolve IDs, never stale indices.
- **Oldest loaded** navigates to the beginning of the loaded window; **Jump to
  latest** resumes following the live tail. On resync, the latest page is refreshed
  while previously loaded older pages remain cached snapshots, not a fully
  revalidated archive.
- The old 500-message truncation is removed. Loaded text stays in memory until
  switching conversations; virtualization bounds render/layout work, **not total
  retained message memory**. This virtualizes messages, not the individual lines
  inside a single enormous Markdown message.

Synthetic **1,000-message** stress mode implies offline/demo operation:

```sh
node prototypes/rune/run-windows.mjs --stress
```

Or, from `prototypes/rune`, capture the reproducible oldest/tail navigation:

```sh
bash run.sh --stress --fps 60 --at 3 \
  --script scripts/virtual-history-interaction.json --snap virtual-history.png
```

### Streaming

- **Live reader:** select a thread to fetch its snapshot, then consume the existing
  backend's `/changes` endpoint every **500 ms**, one request at a time. Edits
  replace messages by ID, deletions remove them, and `resync` reloads the snapshot.
  Errors back off to 3 seconds; stale data is explicitly labeled. This is published
  Discord-message streaming, **not the raw model token stream**.
- **Replay:** choose Streaming replay. Play/pause/restart and select **40 chars/s**,
  **160 chars/s**, or **2,048-character bursts every 250 ms**. These are character
  delivery settings, not model tokens/s. Timer callbacks coalesce under load;
  burst delivery is at most one burst per callback, so a stalled UI can lag the
  selected input schedule. The fixture is `workload.md`, reusable for a future
  identical-input Electron comparison. No such comparison is implemented yet.
- **Markdown:** native headings, emphasis, lists, quotes, tables and syntax-colored
  fenced code, including incomplete fences. Rune Kit caches parsing and supports
  incremental stream parsing. Text is selectable; Copy source copies Markdown.
- **Scroll:** follows while at the bottom, stops following when you scroll away,
  and offers Jump to latest. Pause/restart and live/replay switching do not send
  prompts. Replay pauses live polling, apart from a request already in flight.
- **Visuals:** reuses Electron's JetBrains Mono font and original dark palette,
  pink accent, rounded inset panels, spacing and explicit keyboard focus rings.
  This is a native approximation, not a claim of full client feature/style parity.
- **Workload counters:** delivered characters, update count and active replay
  time; live mutation count includes initial/resync snapshots. These counters do
  **not** measure paint latency or GPU frame rate.

### How to try it

1. Run `bash run.sh --demo --replay` to avoid the live backend entirely.
2. Pause and restart. Select/copy text; compare slow, fast and burst delivery.
3. While text is arriving, scroll up and confirm your reading position stays put.
   Jump to latest and confirm following resumes.
4. Run `bash run.sh` for real threads. Send from the existing Electron/Discord
   client and watch this reader update. A published message/edit must exist before
   this client can display it; backend/Discord latency remains in the path.
5. Repeat on an optimized build and the same workload before judging speed. Rune
   supports `--trace trace.jsonl` and headless frame timing; forced offscreen frames
   are not equivalent to native display presentation or idle CPU.

Reproducible headless interaction: pause, resume, scroll away while text arrives,
jump to latest, and finish in burst mode:

```sh
bash run.sh --demo --replay --fps 20 --at 10 \
  --script scripts/stream-interaction.json --trace /tmp/opencode/rune-stream.jsonl
```

No animation is added to disguise delivery stalls. Markdown rendering borrows
source text instead of copying every message each frame. Replay uses a verified
append-only parse identity, with a new epoch on restart; live data uses the
safe content-checked path because remote edits can rewrite existing text.

## Native shell / UI parity pass

The original 190-point project picker and 260-point flat thread list are replaced
with the **64-point workspace rail + 430-point grouped thread browser** used by
the Electron renderer. Both use the same 12-point outer gutters, 14-point panel
radii, JetBrains Mono and source palette. Project headers, tree connectors,
42-point thread rows, status/unread badges, selected markers, search, filter tabs
and bottom finder now follow the existing workspace structure.

- **All, Active, Working, Attention and Recent** filter loaded sessions. Project
  headings collapse; thread options group by project/state, collapse/expand all
  and mark responses read. All remains the native default, rather than hiding
  idle threads at startup. No new agent capabilities or backend mutations.
- The rail collapses the browser without hiding profile/appearance controls.
  Ctrl+K / Ctrl+Shift+K reveal it again before focusing search. Search keeps its
  native combobox/listbox relationship, keyboard selection and full accessible
  names even when row titles are visually truncated.
- **Appearance:** dark/light; the existing five accents; Original/Charcoal/
  Midnight/Graphite dark backgrounds; Original/Porcelain/Warm paper/Cool slate
  light backgrounds. Colors are copied from `src/styles.css`, including the
  darker light-mode accent ink. Changing a theme also changes conversation,
  Markdown/code, composer, previews and menu surfaces—not just the sidebars.
- **Profile:** GET `/api/chat/profile` reuses the backend's configured default.
  Load a Discord user ID to choose a display profile, refresh it or use the local
  fallback. This does **not** alter Discord message authorship. Avatar downloads
  are HTTPS-only, bounded to 1 MiB, restricted to validated Discord CDN avatar
  paths, never follow redirects and decode off the UI thread. Failure retains a
  local icon fallback. No Discord tokens or other credentials enter Rune.
- Dock menus are native anchored dialogs with focus trapping, Escape/outside
  dismissal and focus restoration. Identity validation errors are associated
  with the labeled input. Theme swatches expose their selected/pressed states.
- Appearance, sidebar visibility, grouping, collapsed groups and display-profile
  selection persist in `preferences.json` next to native app state, separately
  from Electron settings. Demo mode neither reads nor writes these preferences.
  Drafts and unread baselines are still in memory; this pass does not change that.
- Settings include applicable native controls, renderer diagnostics, the existing
  streaming replay, refresh and keyboard-shortcut reference. **Notifications,
  schedules, proposals, plugins, Later/pin workflows, project discovery and
  Electron-specific window controls are intentionally not copied as fake buttons.**

Source evidence: `src/chat/rounded-workspace.css`, `src/chat/workspace.css`,
`src/styles.css`, `src/components/{header-controls,profile-controls,session-row}.tsx`.
`scripts/build-icons.mjs` generates tinted native raster masks from the same
Lucide geometry and approved ThreadDeck brand path; no icon font substitution.

### Sidebar visual-difference refinement

The follow-up styling pass uses fresh computed values from the real renderer:

- **Filters:** transparent 40-point controls, 12-point labels, 8-point gaps and
  the accent **2-point underline** at y=211.3 in the 1440×940 fixture, replacing
  filled tab backgrounds. Selection remains a native pressed-state button; the
  underline follows the chosen filter. The renderer's 240 ms indicator motion
  is not reproduced in this static-matching pass.
- **Rows:** 12/19.8 title typography, source muted/attention color mixes,
  attention weight, the 58-point copy gutter and reserved action-slot geometry.
  Long titles truncate before badges while keeping the full accessible name.
  Hover/keyboard focus brighten the title instead of painting every row solid.
- **Badges:** source 10/15.5 medium-weight labels, 4×6 padding, 6-point dot gap,
  10-point radii, neutral Idle fills and per-status mixes. Light mode uses the
  existing higher-contrast pill tokens instead of washed-out dark-mode colors.
  Unread has no status dot; active unread rows retain their separate status pill.
- **Tree/header/dock:** curved 2-point connectors and header stem, source project
  label/count typography, exact rail top/bottom padding, 23-point theme swatches,
  46-point large avatar and accent-tinted initials.
- **Search:** source 13-point text, 38/35-point text insets, 15-point search glyph,
  border treatment and `/` keycap. The page-level slash shortcut focuses search;
  it does not intercept slashes typed in search, drafts or other editable fields.

### Secondary sidebar motion

The thread browser now opens/closes with a **260 ms** ease-out
`cubic-bezier(.22, 1, .36, 1)`. A persistent clipped slot animates from 442 points
(430-point browser plus its gutter) to zero while the fixed-width browser slides
left and the conversation frame expands. The primary 64-point rail never moves.
This uses Rune's frame/offset motion, not a per-frame application timer or CSS.

- Reversing a toggle mid-flight continues from the presented position.
- Closing immediately makes the retained browser inert and hides it from
  accessibility; its state remains mounted for reopening.
- Reduced Motion snaps to the final layout. A saved collapsed state has no
  entrance animation, and opening search bypasses the slide so keyboard focus
  is available immediately.
- Four runtime tests cover travel/settling, reversal continuity, Reduced Motion
  and instant search opening. The suite now has **16 Rust unit tests**.

Offline native capture (from the repo root, after the Windows build):

```sh
node prototypes/rune/scripts/verify-sidebar-motion.mjs
```

The script captures 150 D3D12 frames on the synthetic 1,000-message workload,
including a rapid reversal. With `ffmpeg` on PATH, `FFMPEG` set, or the normal
`ffmpeg-static` dependency installed, it also writes `sidebar-motion.mp4` beside
the installed executable. It makes no backend requests and does not close any
existing window. Capture CPU timings are recorded separately; they are not
display-present latency measurements.

### Reference verification

```sh
node prototypes/rune/scripts/capture-reference.mjs
node prototypes/rune/scripts/verify-chat.mjs
```

The first command builds the **actual Electron renderer source** in a temporary
directory and captures it in Chromium with synthetic, read-only HTTP fixtures at
1440 × 940 / 1×. It records settled computed layout and the rendered font via CDP;
this is a renderer comparison, **not an Electron desktop/window-chrome capture**.
Reference capture/icon regeneration need the project's normal JavaScript dev
dependencies and Playwright Chromium; ordinary native builds do not.
The second runs the same-size native Windows/D3D12 fixtures. Native geometry
assertions verify rail x=12 / width=64, browser x=88 / width=430 and the first
thread row at x=170 / y=330 / width=316 / height=42, matching the reference. Existing
messaging, receipt recovery, attachment and history navigation checks also run.
The suite now has **16 Rust unit tests and 24 reported native checks**, including
dark/light selected, long-title, unread, working, error, permission, focused and
collapsed fixtures. It asserts the title/badge gutter and underline location and
checks both slash behaviors. Reference capture records matching states and
per-row computed styles; all fixture submissions remain isolated from Kimaki.
An
optional real-avatar check covers the path that HTTP-only fixtures cannot:

```sh
node prototypes/rune/scripts/verify-avatar.mjs "$DISCORD_USER_ID"
```

It requests the selected public profile through the existing bridge, then uses
synthetic inventory and temporary state to verify the actual HTTPS CDN fetch,
image decode and GPU avatar. This check passed for the requesting operator;
no prompts were sent and no live profile selection/captures were retained.
The script explicitly awaits the decoded-image key: headless `--at` frame time
is **not** a wall-clock network wait. The check also caught and locked down the
explicit Rustls provider initialization needed before starting avatar workers.

Remaining differences are deliberate/known: omitted unsupported rail/actions;
existing native thread ordering and the simpler project activity summary;
browser footer and native-specific settings sections; platform text antialiasing,
focus-ring extent, menu shadow/motion and the unchanged conversation header/composer.
This is a **source-matched shell pass, not a claim
of pixel-perfect parity or full settings/workflow parity**.

To install this pass without closing an older native window or losing its
in-memory draft, use:

```sh
node prototypes/rune/run-windows.mjs --ui-preview
```

It launches `ThreadDeck-Rune-UI.exe` beside the normal GPU executable, writes
`ui-gpu-report.json`, and leaves existing Rune/Electron windows and services alone.
The normal launcher still installs `ThreadDeck-Rune-GPU.exe` after you close that
older executable yourself.

## Messaging, drafts, attachments and unread state

- Select an existing thread to compose. **Enter** inserts a newline;
  **Ctrl+Enter** sends immediately and **Ctrl+Shift+Enter** queues through Kimaki.
  Buttons expose the same actions. **Send may interrupt a working agent**; Queue
  waits according to the bridge's existing semantics. No secondary agent harness
  or provider connection is introduced.
- Draft text and staged files stay with their thread while switching projects,
  conversations or replay mode. Drafts are **in-memory only**, not restored after
  exit. Text is limited to the backend's 50,000 UTF-16-unit limit.
- Every deliberate send gets one UUID and **one POST** to `/api/chat/submit`.
  Pending, accepted/intermediate, submitted, failed and uncertain states are
  visible. Receipt checks use GET `/api/chat/operations/{id}`; they **never repeat
  the submission**. Unresolved delivery blocks another send in that thread;
  uploads and active submission/receipt requests also temporarily disable Send.
- Before POST, the intent is written and synced with exclusive-create semantics
  to `%LOCALAPPDATA%\ThreadDeckRunePrototype\operations\{uuid}.json` on Windows
  (XDG state/home `.local/state` on Linux). These files contain **prompt text and
  attachment IDs**; they are private app state, not credentials. On restart, only
  their receipt IDs are checked. Submitted/failed receipts remove the journal;
  failed prompts can be explicitly restored without sending or overwriting a
  newer draft. A malformed journal blocks sends rather than losing safety state.
- A network failure is **uncertain**, not proof that nothing happened. If receipt
  checks remain unavailable/unknown, verify the thread in Discord before doing
  anything else; do not delete a journal or resend merely because a POST timed
  out. There is deliberately no automatic resend or unsafe "force retry" button.
- **Attach files** uses Rune's native multi-file picker. Up to **10 files**,
  **10 MiB each**, are read/uploaded off the UI thread through `/api/chat/files`.
  File-only prompts work; each staged file can be removed before sending. Failed
  uploads leave successful files in the original thread's draft. Unsent/removed
  uploads use the existing backend's unused-upload expiry (10 days), without
  permanently pinning transient native drafts on disk.
- Published attachments have **Preview** and **Open attachment** actions. Native
  GPU image previews decode raster files up to 10 MiB; supported UTF-8 text/code
  previews read at most 128 KiB and display at most 32,000 characters, as plain
  selectable text. Preview errors are visible, and switching threads discards
  late results. Other formats/large files can be opened/downloaded using the
  default browser through the existing validated local attachment route.
- Unread markers use snapshot **responseAt** timestamps, refreshed every **10 s**,
  not generic session updates. Existing history is baselined at startup; new
  responses in other threads show **Unread response**. Opening/reading the live
  tail marks the current response as seen. This state is in memory and does not
  track Windows foreground focus, emit notifications or modify Electron's unread
  state. Live tail-gap protection remains independent of the composer.

### Repeatable messaging checks

From `prototypes/rune`, `cargo test --locked` covers matching, journal exclusivity,
terminal-state locks and non-destructive restoration. After the Windows build:

```sh
node prototypes/rune/scripts/verify-chat.mjs
```

Run that Node command from the repo root in WSL. It copies a **separate test
executable**, uses temporary app state and an isolated loopback HTTP fixture,
then removes its test state/executable. It never submits to the real backend.
The Windows RTX/D3D12 suite verifies draft isolation; multiline/keyboard actions;
Send vs Queue; duplicate-click blocking; lost-acknowledgement receipt recovery;
restart recovery; failed-state restore affordance; native file selection/upload;
file-only submissions; text and GPU image previews; off-page message navigation;
and unread response markers. Synthetic screenshots can be retained outside the
repo. The real bridge's protocol/capabilities were checked read-only; **no live
agent prompt was sent during verification**.

## Scope and limitations

- Projects, linked threads, latest published messages and scrollable columns.
- Initial history is the backend's latest page, with explicit earlier-page loading
  and message-level virtualization. Sending, queueing, attachment upload/preview,
  per-thread in-memory drafts and response-based unread markers are implemented.
  No browser frontend, tray integration, new-thread composer or persisted drafts.
- Markdown link opening is not wired to an application handler; this slice is for
  rendering, selection and copying, not browser navigation.
- Demo data is explicitly synthetic; it is not a live backend verification.
- Native **Windows/D3D12** is the verified hardware path; Linux/WSLg builds remain
  available, with the software-Vulkan limitation described below.
- No performance verdict yet. Measure optimized builds, identical conversations,
  startup-to-usable, interaction timing and whole-process-tree memory before
  comparing it with Electron. Debug build numbers are not an adoption benchmark.

All prototype files live here; deleting the worktree later does not uninstall
the separately installed user-local Rust toolchain or shared Cargo caches.

## Initial verification (2026-12-10)

- `cargo build --locked` succeeded with Rust 1.100.1.
- Offline GPU snapshot and accessibility tree rendered successfully.
- A realtime headless interaction loaded **11 real projects** and opened a thread
  with **50 published messages**, verified in the rendered element tree.
- A separate native **1280×820 X11/WSLg window** launched successfully and was
  confirmed with `xwininfo`; the existing client and services were not replaced.
- Local first-build disk use: **1.8 GB** target output, **715 MB** shared Cargo
  cache, **600 MB** toolchain. These are this machine's measurements, not limits.
- Headless debug rendering exceeded a 60 fps budget; this is **not evidence of a
  speedup**. Subsequent optimized offscreen results and adapter limitations follow.

### Streaming slice verification

- Debug build passed after adding native Markdown/syntax highlighting and the
  borrowed-source render path.
- Isolated HTTP fixture exercised live upserts, deletes, cursor advancement and
  `resync`, including Unicode, without sending prompts to a real agent.
- The real current conversation loaded through the existing backend with native
  Markdown rendering and incremental polling enabled.
- Headless scripts verified pause, burst completion, UTF-8 boundaries, scrolling
  away during delivery, and Jump to latest restoring tail following.
- The combined interaction scenario completed all **2,083 Unicode characters**
  and returned to the stopped Play state. This establishes behavior, not speed.
- Optimized `preview` compilation passed. The same 10-second scripted workload
  ran at a requested 60 Hz offscreen: frame CPU p50 **60.46 ms**, p95 **124.11 ms**,
  with **488/600** post-first frames over 16.67 ms. This is not a 60 fps result.
- The updated **1440×940 native window** was launched from the optimized build;
  the earlier prototype process was closed, not the Electron client or backend.
- With both debug and optimized builds retained, target output totals **4.0 GB**;
  shared Cargo cache is **721 MB** and the toolchain **600 MB** on this machine.

### History / virtualization verification

- Native RTX/D3D12 checks found real message-body text via the existing history
  index and loaded **100 real published messages** through earlier-page loading.
  Temporary real-conversation captures were removed after verification.
- An isolated HTTP fixture verified page deduplication, preservation of newer
  live edits, no resurrection of observed deletions, and retention of loaded old
  pages across a latest-page resync. The visible message anchor moved **0.0 px**
  after prepending the historical page in that fixture.
- Delayed-search fixtures verified stale-response rejection, closing-search
  cancellation, recovery through indexing/error retry, and valid keyboard
  selection when a refreshed result set shrinks from three rows to one.
- The **1,000-message** variable-height fixture mounted **10 message rows** at the
  tail, not 1,000, and successfully navigated to the oldest message and back.
- Its 181-frame, requested-60-Hz offscreen navigation run measured frame CPU p50
  **0.338 ms**, p95 **1.250 ms**, p99 **4.006 ms**; **0/180** post-first frames
  exceeded 16.67 ms. GPU initialization was **336.1 ms**, first frame **24.10 ms**.
- The existing streaming pause/scroll/jump/burst scenario still passed after
  virtualization: p95 frame CPU **1.609 ms**, **0/600** post-first frames over the
  budget. These are synthetic offscreen CPU timings, not display-present latency
  or an Electron comparison.

### Linux/WSL software-rendering limitation

Direct Vulkan adapter enumeration exposed only **llvmpipe (LLVM 17.0.6)**,
device type **CPU software renderer**. No hardware Vulkan adapter was available.
Rune's Linux renderer uses Vulkan, so this environment cannot establish the
hardware-GPU performance claim, even in an optimized build. Native interaction
can still be tested, but a Windows build using D3D12 (or a working hardware Vulkan
configuration) is needed for a meaningful hardware-accelerated speed evaluation.
No display driver or system graphics configuration was changed.

### Verified native Windows hardware result (2026-12-10)

The native application was built and launched successfully. Its **actual frame
compositor** reported:

- Adapter: **NVIDIA GeForce RTX 3080 Ti**
- Backend: **Dx12**, device type **DiscreteGpu**, `hardware: true`
- Driver: **32.0.16.1088**

The window remained responsive. A separate native Windows headless interaction
loaded the real current conversation from the existing WSL backend, rendered
Markdown and enabled incremental polling on that same RTX/D3D12 renderer.
The earlier WSL/software-rendered prototype was closed; Electron and the backend
were not restarted.

The same synthetic 10-second, 601-frame, requested-60-Hz offscreen interaction
scenario (pause/resume, scroll-away, jump, burst finish) produced:

| Metric | WSL / software Vulkan (earlier) | Native Windows / RTX D3D12 |
| --- | ---: | ---: |
| Frame CPU p50 | 60.460 ms | 0.675 ms |
| Frame CPU p95 | 124.105 ms | 1.304 ms |
| Frame CPU p99 | 130.557 ms | 2.096 ms |
| Post-first frames over 16.67 ms | 488 / 600 | **0 / 600** |

Windows GPU initialization was **841.1 ms**, with a **22.90 ms first frame**;
those costs are not hidden by the steady-state figures. These runs differ in OS,
backend, text stack and instrumentation; this is **not** an Electron comparison,
an isolated GPU-only causal benchmark, display-present latency, or proof of a
universal speedup. It verifies that the intended hardware renderer works and
gives a much better basis for hands-on interaction testing.

Native verification outputs (synthetic data only) are retained locally in
`%LOCALAPPDATA%\ThreadDeckRunePrototype`: `gpu-benchmark.json`,
`gpu-benchmark.log`, `gpu-benchmark-tree.json`, `gpu-benchmark-trace.jsonl` and
`gpu-streaming.png`. The ordinary `gpu-report.json` identifies the still-running
interactive window by PID, separately from transient verification processes.
Temporary real-conversation tree captures were removed after verification.
With the Windows target added, build output totals **5.2 GB**, the separate
cross-toolchain cache **701 MB**, and the native Windows executable is about
**81 MiB** (plus its small unwind DLL and local synthetic verification outputs).

Cargo can warn that the pinned `sctk-adwaita` patch is unused: this minimal build
does not enable the optional Wayland client-side decoration feature. The patch
remains pinned alongside Rune's other required forks for consistent dependency
configuration.

On this machine sudo required a password. Instead of changing system packages,
the missing X11 runtime libraries were downloaded with `apt download` and
extracted using `dpkg-deb -x` into the ignored `target/native-libs` directory;
`run.sh` adds that directory only to this application's library search path.
These files are not part of the source branch and must be installed or extracted
again on a fresh machine.
