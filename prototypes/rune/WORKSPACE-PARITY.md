# Electron workspace audit for ThreadDeck Rust

Source audit: 2026-12-11. Reference files were read from the current Electron
checkout at `/home/santiago/projects/ThreadDeck`; that checkout was not modified.
This inventory is not a replacement claim. Checked chat features do not imply
workspace parity. All automated verification uses isolated synthetic backends.

## Projects and conversations

| Workflow | Electron contract and evidence | Rust state |
| --- | --- | --- |
| Discover folders | `src/chat/project-browser.tsx`, `server/projects.ts`, `shared/projects.ts`: backend-machine absolute paths, parent/locations, registered/repository labels, one-level browsing capped at 500, no hidden/dependency crawl. | Native virtual folder browser, explicit path, parent/locations and bounded listing implemented. |
| Register a project | `POST /api/projects/register` with directory and optional known guild; backend canonicalizes paths, reuses existing registration, requires a guild when ambiguous and confirms the new channel. | Explicit confirmation, guild choice and acknowledgement. On uncertain completion, refresh via GET; no automatic repeated POST. Registration alone never starts an agent. |
| Create a conversation | `src/components/project-create-button.tsx`, `src/chat/pane.tsx`, `shared/chat.ts`: select a registered project; the first explicit prompt submits `projectId` instead of `threadId`. Receipt carries the created thread/session. | Native registered-project chooser (including empty projects), Ctrl+Shift+N current-project entry, separate durable project drafts with cross-window revision protection, protected uploads, project command catalog and one-shot first Send/Queue. Only a validated submitted receipt supplies the real thread/session and selects it. Restart reconciles read-only, never automatically repeats POST. |
| Rename | `src/components/rename-session-dialog.tsx`, `server/sessions.ts`, `shared/sessions.ts`: 1–100 character single-line title; `/api/sessions/:sessionId/rename`, not thread ID. Changes OpenCode and linked Discord title; errors can mean partial completion. | Native acknowledged title dialog, preserved inventory session IDs, uncertain-result read-only check and shadow-safe `/rename` control routing implemented. Ordinary drafts stay intact; only the exact invocation is consumed after acknowledgement. |
| Navigation | Electron workspace and chat navigation preserve the selected conversation/search context. | Window-local bounded Back/Forward and restored title/history queries implemented; drafts are not navigation payloads. |

Project registration never silently becomes conversation creation. The folder
browser still stops at registration; the sidebar's New conversation chooser
explicitly opens a registered project's draft. `project-drafts/<projectId>.json`
uses the same private locking/CAS primitives as existing thread drafts, without
changing their paths. In-memory `project:<id>` editor keys never enter thread or
history routes. Each namespace has its own backend attachment owner. Project
journals retain failed payloads across restart for explicit restoration; uncertain
payloads cannot be restored/resubmitted. A submitted project journal is removed
only after receipt-driven selection; closing or navigating away cannot lose the
identity needed for later read-only reconciliation. Model/rename session controls
remain unavailable until a real conversation exists.

Verified: Rust namespace/CAS, exact submission target, legacy journal compatibility
and independent backend-owner tests; native Windows D3D12 synthetic fixtures cover
first Send/Queue, empty registered projects, no mutation on opening, preserved
conversation drafts, project draft restart, actual main/detached editor conflict,
attachment protection/restore gates, invalid receipts, lost acknowledgement and
interrupted/failed creation recovery. No real agent prompts or registrations were
sent. Existing Electron and its storage are unchanged.

## Schedules

Evidence: `server/schedules.ts`, `shared/schedules.ts`.

- `schedules-v1` gates listing and mutations. `schedule-names-v1`/`namesSupported`
  gates names; do not show unsupported edit controls.
- GET `/api/schedules`; POST `/api/schedules` for create/edit/run/delete.
- Every mutation has a UUID. Edit/run/delete carry the published revision hash.
  GET `/api/schedules/operations/:uuid` reconciles uncertain completion.
- Preserve cron/one-time kind, timezone, next execution, full instruction,
  project/thread targets, agent/model, concurrency, execution/failure state,
  pre-run metadata and editability. Running can start real work; tests must not
  use the actual backend.
- Native read-only inventory/details now preserve full instructions, timezone,
  destinations, concurrency, agent/model, shell metadata and dispatch errors.
  The schedules-v1 gate prevents even GET on unsupported bridges. Native D3D12
  synthetic checks cover successful listing, unavailable and unsupported bridges;
  hidden conversations do not acquire read receipts or suppress notifications.
- Native create/edit/run/delete now use UUID operation receipts. A private,
  backend-port-scoped journal (`schedule-operations-<port>/current.json`) stores
  the full request durably before the sole POST. OS file locks prevent competing
  windows/processes claiming another mutation. Reopening only reconciles with
  GET; unknown, malformed or unavailable results retain the payload and lock.
  Final receipts cannot regress. Explicit unknown-result dismissal warns that it
  does not cancel anything and requires inspecting schedules/Discord first.
- Names require both schedule-names-v1 and namesSupported. Edit sends only changed
  supported fields and the original published revision. Unchanged expressions
  preserve timezone; changing one resets UTC. Thread/notification destinations,
  pre-run commands and advanced settings are never rewritten. Revision rejection
  refreshes inventory and retains fields. Failed create/edit fields survive
  restart for explicit restoration, never automatic retry or revision rebasing.
- Run/Delete have focused native confirmation dialogs. Run explicitly warns about
  shell pre-run execution, one-time consumption/cron advancement and dispatch not
  being AI completion. Open thread requires an exact receipt session/thread match
  in a fresh connected registered-project inventory; no synthetic conversation.
- Verification: 86 Rust client tests + adapter test; Windows cross-build; complete
  native synthetic regression on RTX/D3D12 (including lost acknowledgement,
  restart recovery, second-window locking, invalid receipts, failed-field restore,
  name gates and verified/unverified receipt navigation). Unsaved schedule editors
  defer window close/quit until explicit discard; submitted fields are journaled.
  All schedule mutations in tests target the isolated fixture, never real routines.
- Stored IANA timezone and local next-run rendering now include explicit UTC
  offsets and DST, with the exact backend timestamp retained. Invalid timestamps
  and stored zones have honest fallbacks; failed occurrences never claim a future
  run. Native creation has the same three UTC cron presets as Electron (custom
  expressions remain editable). Presets do not save, dispatch or change edits.
- A project-grouped schedules sidebar replaces conversation navigation while this
  workspace is open, with full-instruction/project Unicode search, kind filters
  and collapsible groups. Filtering does not change selected details or receipts;
  unregistered-project records remain visible. Detached/hidden-sidebar windows
  retain an inline navigation fallback. Rust tests (89 + adapter), Windows build
  and targeted native D3D12 schedule suite pass, including preset payload, search,
  collapse and filter assertions. English date labels are currently fixed; OS
  locale-dependent date ordering and broader narrow/light/focus/platform comparisons
  remain acceptance work.
- **Remaining polish/acceptance**: broader narrow/light/focus/platform comparisons.
  These are not a claim of complete visual or human acceptance parity.

## Proposals

Evidence: `src/proposals/pane.tsx`, `src/proposals/use-proposals.ts`,
`server/proposals.ts`, `shared/proposals.ts`.

- GET/POST `/api/proposals`: ingest, decide, launch, reconcile, resolve.
- Keep inbox/progress/snoozed/done/dismissed states, evidence and rationale,
  project association, revisions, reason and snooze metadata.
- Launch requires explicit approach (plan/investigate/implement), prompt review,
  fresh connected project inventory and a UUID. An interrupted launch is
  reconciled, never automatically launched again.
- Native proposal inventory/details now have a separate rail/workspace and grouped
  project sidebar, all six status filters and Unicode title/summary/project search.
  Full rationale, prompt, evidence, review timestamps, decision/snooze metadata,
  session IDs and launch/receipt/error/resolve metadata remain visible. Pending
  delivery is explicitly guarded, not mistaken for AI completion. Invalid UUIDs,
  revisions, enums, duplicate IDs and receipt identity mismatches reject inventory.
  Unregistered projects remain inspectable. Reading uses GET only; proposals have
  no published capability flag, so an unsupported endpoint reports unavailable.
  Hidden conversations neither gain read receipts nor suppress notifications.
- Verified: 92 Rust client tests + adapter, Windows cross-build and complete native
  RTX/D3D12 synthetic regression (146 lines, all green), including all proposal
  statuses, guarded delivery, malformed metadata, Unicode search, collapse and
  return navigation. Render tests cover dark/light and hidden-sidebar fallback.
- Native decisions now explicitly review a note and original revision before
  Snooze (24 hours from confirmation), Dismiss, human Mark done or Return to inbox.
  A fresh connected registered-project snapshot is required before the sole POST.
  The private port-scoped proposal journal claims a local UUID across processes,
  but sends only the strict decision payload (the backend does not accept this
  local UUID). Exact returned fields and a changed revision acknowledge a decision.
  Lost/rejected/malformed responses retain the full reviewed payload and error
  across restart. There is no decision-operation lookup: later GETs cannot prove
  that an unacknowledged decision was never dispatched. An explicit checked warning
  is required to release an uncertain local guard; no automatic resend or rebase.
  Unsaved decision editors guard close/quit and require explicit discard.
- Verified: 94 Rust client tests + adapter, Windows cross-build and targeted native
  D3D12 fixtures for strict payloads, Unicode notes, snoozes, human done, stale
  snapshot refusal, discard and restart after lost/rejected/malformed responses.
  All POSTs use synthetic loopback proposals, never real user decisions.
- HTTP(S) evidence references now open in the OS browser only on explicit pointer
  or keyboard activation. Shared URL validation rejects credentials, file/script/
  data protocols; control characters are also rejected. Code/file references stay
  selectable inert text. No remote evidence is fetched on inspection; browser
  errors are announced in the proposal workspace. Render/unit tests distinguish
  safe links from inert references, with native D3D12 tree checks (no browser launch
  in tests).
- Linked sessions now open only after a new GET snapshot confirms a fresh connected
  unique registered project and exact session/thread pair. Submitted launch/session
  identity mismatches reject proposal inventory. Missing, ambiguous or stale
  inventory is an announced error, not permission to synthesize a conversation.
  Unit tests cover project/session duplicates, stale/missing timestamps and wrong
  IDs; native D3D12 fixtures cover confirmed and unconfirmed navigation without POSTs.
- Native launch now requires explicit choice of Plan/Investigate/Implement and
  confirmation of the registered project and full editable starting prompt. Any
  prompt/approach edit resets that review. The original proposal revision and full
  unprefixed prompt enter the same cross-process one-shot journal before the sole
  launch POST. The backend, not the client, adds the approach instruction. A fresh
  connected project snapshot is checked immediately before claim/dispatch.
  Restart loads retained fields but never resends, rebases or launches automatically.
  Pending/failed/unknown bridge delivery remains guarded; only exact matching
  launch UUID/project/prompt/approach and submitted session identities acknowledge
  delivery. The local normalized journal envelope is not AI-completion evidence.
  Unsaved launch editors guard native close/quit; submitted fields remain durable.
- Verified: 98 Rust client tests + adapter, Windows build and native D3D12 fixtures
  for explicit review, unchanged/unprefixed prompts, durable-before-POST ordering,
  restart after submitted/pending/failed/rejected/lost/mismatched acknowledgements,
  stale-project refusal and native close/discard guards. Tests never dispatch a real
  proposal or agent prompt; all proposal POSTs terminate at the synthetic fixture.
  The complete native D3D12 regression suite also passes after these changes,
  including existing desktop, schedules, project/draft/window and chat safeguards.
- Explicit Check delivery status now POSTs only the strict reconcile payload with
  the existing backend launch UUID, after fresh registered-project verification.
  This calls bridge operation lookup, never submit/reserve. Exact matching stored
  launch identity/prompt/approach can settle the retained local journal; missing,
  malformed, mismatched or unknown results keep the guard. Submitted delivery is
  never confused with AI completion. Normal GET refresh and restart do not invoke
  reconciliation automatically. Recovery actions precede long evidence; the full
  retained reviewed payload remains inspectable in a keyboard-accessible disclosure.
- Verified: 99 client Rust tests + adapter, Windows build and targeted native D3D12
  fixtures for remote and locally journaled launches, exact submitted settlement,
  unknown/error/mismatched responses and no automatic reconciliation on restart.
- Unknown/failed unresolved delivery now has a separate explicit backend-resolution
  review. It warns to inspect Discord and check delivery first, requires a checked
  acknowledgement, and never cancels/undoes work or implies AI completion. Only the
  strict `{action:resolve,id,requestId:<existing launch UUID>,checked:true}` is sent.
  A new local UUID and full original launch/project/prompt/approach are durably
  retained in a separate port-scoped `proposal-resolutions` journal before dispatch.
  The original launch journal is neither overwritten nor discarded to make room.
  Stable paired journal locks atomically block competing decisions/launches and
  resolutions across processes. Fresh connected registered-project and exact launch
  evidence are checked before the sole POST; there is no silent retry or rebasing.
- Resolution acknowledgement requires the same launch/project/prompt/approach and
  positive `resolvedAt` evidence in the returned full inventory, not an operation
  receipt. Read-only GET recovery can settle lost acknowledgements and the matching
  original launch record. Missing, rejected, malformed or mismatched evidence keeps
  the durable context and local errors guarded across restart. Local dismissal is
  explicitly checked and does not change the backend guard. Exact final backend
  evidence takes precedence over uncertain local-error timestamps; final journal
  receipts still never regress. Local journal polling does not disable confirmation
  controls while either proposal review/editor is active.
- Verified: 103 Rust client tests + adapter, Windows cross-build, targeted native
  proposal fixtures and the complete RTX/D3D12 synthetic regression. Fixtures cover
  unchecked/stale refusal, durable-before-POST strict identity, lost/rejected/
  mismatched replies, read-only restart, paired-journal concurrency and preservation
  of the original reviewed launch. No real proposals, prompts or schedules were run.
  A normal GET refresh does not reconcile a bridge operation. Catch Up is not a
  substitute for Proposals.

## Plugins and Calendar

Evidence: `shared/plugins.ts`, `server/plugins/http.ts`,
`src/plugins/manager.tsx`, `src/plugins/views.tsx`.

- GET `/api/plugins` reports enabled/available/reason/timezone; POST sets the
  enabled flag. Plugin operations use `/api/plugins/:id/:operation`.
- Current first-party contribution is Calendar, backed by WeekTrace retained
  activity/Git evidence. Disabled plugins retain saved reports. Availability
  errors must remain visible. This host is not a third-party code sandbox.
- Native Plugins workspace now lists the published first-party Calendar definition,
  enabled/available state, setup reason and exact backend timezone. Unknown/duplicate
  plugin IDs and malformed metadata disable changes. WeekTrace setup opens only on
  explicit OS-browser activation; listing never executes plugin operations or loads
  an embedded/runtime extension. No invented capability gate or third-party loader.
- Enable/disable has an explicit lifecycle review (disabling stops collection and
  retains saved reports). A port-scoped private `plugin-settings` journal durably
  claims the strict `{id:calendar,enabled:<boolean>}` payload before one POST; its
  local UUID never enters the backend payload. A fresh settings read checks the
  reviewed previous value before claim, without pretending the backend has CAS.
  Lost/rejected/mismatched replies retain context and errors; recovery only GETs.
  Exact desired setting observation can acknowledge recovery, not plugin execution,
  collection completion or report generation. No automatic POST/retry on restart.
  Uncertain local dismissal warns to inspect settings/other clients and does not
  undo anything. Hidden conversations do not gain read receipts or suppress alerts.
- Verified: 106 Rust client tests + adapter, Windows build, targeted native Plugins
  fixtures and complete RTX/D3D12 synthetic regression. Tests cover available and
  unavailable settings, reasons/timezones, malformed metadata, reviewed enable and
  disable, cancel, durable-before-POST, lost/rejected/mismatched acknowledgements,
  restart and return navigation. No real plugin settings or operations were changed.
- Native Calendar now has a real nested Plugins workspace for cached exploration
  and exact saved report UUID/link loading. The published strict `read` and
  `saved` POSTs do not themselves request collection. Date/range/IANA-zone and
  reporting-directory controls, previous/next/current Sunday weeks, report-project
  display filters, grouped daily activity, full first-request/outcome/commit details,
  usage/coverage and preserved full JSON evidence are available. Invalid dates,
  mismatched saved IDs/ranges/zones, duplicate sessions/projects and dangling blocks
  are rejected. Missing evidence stays unavailable, not zero or failed work.
- Recorded conversation navigation re-reads a fresh connected registered inventory
  and requires a unique exact session/thread (and recorded guild when present).
  No directory-only conversation is synthesized. Late results cannot steal another
  workspace/detail selection. Native modal focus/return and acknowledged snapshot
  link copy are included; links open the existing web client's exact local snapshot.
- Verified: 110 client Rust tests + adapter, Windows build and targeted native
  RTX/D3D12 fixtures for cached/saved reads, invalid/empty/error reports, retained
  activity details, exact and unavailable session navigation, and return to Plugins.
  No real plugin or report operations were run. The initial full native attempt
  reached 67 passing groups before its 25-minute timeout; the later extended run
  with collection support completed successfully (154 lines, all green).
- Calendar opens and range changes refresh missing or stale reports using the
  Electron cache lifetimes. Manual Refresh forces a check and collection. The
  private port-scoped `calendar-collections` journal claims a local UUID and exact
  request before the sole strict `refresh` POST. Fresh plugin settings must still
  be enabled/available. The local UUID is never sent to this endpoint. An HTTP
  acknowledgement means only that the refresh request was acknowledged, never
  that a report finished or any coding task completed. Visible active collection
  polls only `read`; saved snapshots cannot refresh. Leaving does not cancel work.
- Lost/rejected/malformed refresh responses retain their full payload and error
  across windows/restart, with no automatic retry or TTL refresh. There is no
  backend collection-request lookup; observing a new report does not retroactively
  acknowledge an unknown request. Explicit read of the retained range is separate
  from collection. Unknown local dismissal requires checked inspection of status
  and other clients and does not cancel/undo/delete anything. Checked
  confirmation pauses local journal polling so buttons remain stable.
- Verified: 112 Rust client tests + adapter, Windows cross-build, targeted native
  D3D12 fixtures for exact durable-before-POST collection, request acknowledgement,
  active-status read polling, lost/rejected/mismatched replies, restart/second-client
  guards, checked local dismissal and cancellation without collection. Complete
  native RTX/D3D12 regression passed. Every collection used the synthetic fixture;
  no real WeekTrace engine, plugin setting, schedule, proposal or agent was run.
- Native Calendar now renders a responsive 24-hour day/week grid with the published
  lanes, minute offsets and durations. Day headings remain visible while hours
  scroll; narrow grids scroll horizontally. Initial 07:00 and bounded window-local
  range/zone/project-scoped offsets are retained independently of chat reading.
  Minimum block hit targets never add reported time; repeated DST clock hours keep
  their exact timezone offsets. Invalid cross-day timestamps and negative evidence
  counts are rejected. Project colors are accepted only as safe hex colors.
- A dedicated Calendar sidebar (inline when hidden/detached) replaces conversation
  navigation with project filters, daily activity bars, repository/day evidence,
  token breakdowns, delegated calls, branches, no-linked-commit sessions, summaries,
  follow-ups and coverage. Unavailable Git/usage is not shown as zero; historical
  branches are not inferred from current containment. Full JSON evidence remains
  available in addition to these structured views. Modal detail focus returns to
  the actual grid/summary trigger. Valid recorded Discord IDs have a separate
  explicit browser fallback; no external URL is opened by tests.
- Dates/timezone, multiple reporting directories (one per line), and saved snapshot
  UUID/link controls live in a bounded keyboard-focus-managed dialog. Range errors
  are announced and associated with invalid fields; cached range edits never collect.
  Saved reports remain immutable and exact local links have acknowledged clipboard
  feedback. Dark/light and fractional-scale native captures were visually inspected;
  clipped always-visible form rows found during inspection were replaced with this
  compact control surface rather than weakening tests or hiding missing controls.
- Verified: 115 Rust client tests + adapter, Windows cross-build, targeted Calendar
  native fixtures (including multiline reporting paths, invalid-zone input, project
  filter empty/restore, structured evidence, dark/light), and complete RTX/D3D12
  synthetic regression (154 lines, all green). Tests used only temporary native state
  and `ThreadDeck-Rune-Verify.exe`; no real settings, reports or agent work were run.
- **Remaining acceptance**: broader Electron/native visual comparisons, narrow-window
  keyboard/screen-reader/platform and human coding checks. Native intentionally
  requires explicit collection rather than Electron's automatic stale-cache TTL
  refresh. No claim that Electron can be replaced yet.

## Settings and platform integration

Evidence: `src/components/appearance-settings.tsx`,
`src/components/notification-settings.tsx`, `shared/chat.ts`,
`src/chat/html-preview.tsx`, `src/chat/slash-picker.tsx`.

- Rust already persists independent dark/light backgrounds, accent, identity,
  grouping/filter/sidebar preferences. Source-level comparisons remain required
  for narrow/focus/error/hover/motion states and platform/locale formatting.
- Electron desktop notification preferences are IPC, not a discovered HTTP API.
  Native pause, completion/attention alerts, sounds and close-to-tray now use
  Rust-owned settings; see `DESKTOP-PARITY.md` for verification and OS limitations.
  Electron's settings are never altered to simulate parity.
- Composer controls have core mature-engine optional expanded-editor Vim with an
  independent persisted default-on toggle; advanced command/search/macro and block
  presentation remain (`CHAT-PARITY.md`), alongside inline visual
  comparisons. Separate trusted native recording/playback companions now work;
  see `CHAT-PARITY.md` for their boundaries and verification. Uploaded-audio
  transcription intent requires both
  published `audio-prompt` capability and the strict uploaded-file `audioPrompt:true`
  wire field. Like Electron, the first supported audio upload is selected only when
  capable; a labeled keyboard-operable checkbox can choose a different single audio
  file or explicitly send it as an ordinary attachment. Upload/toggle never sends or
  transcribes. A visible notice explains that explicit Send/Queue transcribes/runs
  the audio and publishes the recording/transcript to Discord. Slash invocations,
  multiple selected files, unsupported audio names and missing capability block
  submission before journaling or draft consumption. Capability loss never silently
  downgrades retained intent; it remains possible to uncheck it.
- Audio selection is retained in the existing private revisioned drafts and one-shot
  delivery journals; legacy files default to ordinary attachments. CAS includes the
  metadata, so another window cannot silently overwrite it. Restored payloads remain
  unavailable until reattached, and uncertain audio delivery only checks receipts,
  never resends or re-transcribes automatically. Local `available` never enters the
  strict backend file payload. Recording/playback use distinct fixed trusted hosts,
  never the untrusted HTML preview; their separate-window placement still differs
  from Electron's inline recording/player UI.
- Verified: Rust tests for capability/intent/slash/type/count gates, legacy and wire
  serialization and cross-revision audio metadata; Windows cross-build and native
  D3D12 fixtures for default selection, single-file switching, opt-out, exact Send and
  Queue payloads, durable-before-POST intent, unsupported bridges, restored drafts,
  keyboard invocation refusal and lost-acknowledgement restart. All uploads/POSTs are
  synthetic; no actual transcription service, microphone or real agent was invoked.
  Final verification passes 119 client + 2 helper + 1 native-adapter Rust tests and
  the complete RTX/D3D12 synthetic regression (156 lines).
- Native HTML defaults to inert, line-numbered source. Explicit Open isolated
  static HTML window transfers the complete bounded UTF-8 document (10 MiB) by
  pipe to a standalone WebView2 companion, not Rune or an application-origin webview.
  A response-header CSP creates an opaque sandbox and denies scripts, network,
  frames, objects, forms and base URLs; static inline CSS and data images/fonts work.
  Attachment meta policies cannot relax the response-header policy. Browser-level
  JavaScript is also disabled, with no IPC handler, extensions, clipboard access,
  devtools, permissions, context menus, popups or downloads. Exact initial navigation
  is one-shot; all later navigation is denied. No unsafe/trusted interactive mode.
- A native all-resource request firewall is installed **before** document navigation.
  Only the exact custom-protocol document is served locally; other requests receive
  empty 403 responses without network I/O. This is necessary: the real hostile-link
  fixture found that a navigation callback/CSP alone did not prevent all browser
  speculative traffic. The regression asserts zero requests to a synthetic sink,
  not merely an unchanged URL. DNS prefetch is disabled by header; browser background
  networking/speculative features are additionally disabled. This is attachment
  isolation, not a claim that WebView2's engine/OS performs no background activity.
- Source, copy and protected download stay independent. Renderer-loaded feedback is
  acknowledged by the helper, not guessed from spawn. Close/Escape, navigation and
  window/process exit close its input lifeline; only a nonresponsive exact owned
  helper may be terminated after graceful shutdown. Late loads cannot reopen a
  dismissed preview. Each renderer has a unique temporary InPrivate profile; no
  Electron, real app, backend, draft or browser profile enters the companion.
- Windows builds include `threaddeck-html-preview.exe` and Microsoft's GNU loader
  `WebView2Loader.dll` beside the app; the existing `libunwind.dll` is still required.
  The main Rune executable does **not** import WebView2Loader and continues working
  without the companion/runtime. Missing companion/runtime, unsupported OS, malformed
  UTF-8, oversized/error responses retain an announced source/download fallback.
  Build and verification never install these files over the user's actual apps or
  shortcuts. The intentional difference from Electron is a separate static window,
  not an embedded iframe or JavaScript trust mode.
- Verified: Rust workspace units, Windows cross-build, actual WebView2/Playwright
  hostile-document fixtures (opaque origin, script/CSP relaxation, images/styles,
  refresh, forms, links/local files, popups, downloads, network and no IPC), malformed
  pipe inputs and lifeline shutdown; native D3D12 integration covers explicit render
  acknowledgement, missing companion, inert source, dark/light fractional scale,
  cap/error/UTF-8 fallback and Escape during a late load. Every test uses temporary
  state, a disposable `ThreadDeck-Rune-Verify.exe` and synthetic attachments, never
  real agent prompts. Full native RTX/D3D12 regression also passes (155 lines),
  alongside 116 client, 2 helper and 1 existing native-adapter Rust tests. Wider
  visual/platform/screen-reader/human gates remain open.
- Automatic inline slash suggestions are implemented alongside the explicit
  picker. Only explicit Send/Queue/Apply actions can dispatch work.

## Acceptance still outstanding

No Electron replacement until all supported workspace surfaces above are
implemented, visual/platform comparisons are recorded, and a human validates an
actual coding conversation (Send/Queue/attachments). No real agent prompts are
permitted in automated tests, including schedule runs and proposal launches.
