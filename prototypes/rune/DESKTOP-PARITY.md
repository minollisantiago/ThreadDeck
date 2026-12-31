# Native desktop parity

This work is separate from the continuation thread's project/thread management,
schedules, proposals, plugins, HTML, audio and Vim work. Electron stays intact.

## Standalone Windows startup

Implemented `--launch-services=<config.json>` using the existing
`scripts/services.mjs` supervisor, never the Electron launcher. Install a current
Rust build with `node prototypes/rune/install-shortcut.mjs --exe <name.exe>
--standalone`. Installation only writes Rust-owned configuration/shortcuts: it
does not start services. `THREADDECK_SERVICES_ROOT` can explicitly select the
existing backend checkout; otherwise the clone's primary worktree is used.

The native startup screen reports WSL/dashboard/Kimaki progress and errors,
offers an explicit Retry and the Rust-owned startup log. Readiness requires all
three supervisor phases and a bounded, successful dashboard snapshot probe.
One service owner is shared by all native windows. Its private heartbeat lease
keeps owned services alive; the existing supervisor reuses external services.
Shutdown releases only this lease and, after a grace period, its own WSL wrapper;
it never searches for/kills external processes or restarts an existing bot.

Verified: unit tests for quoting, invalid config/progress and owned lease cleanup;
Windows cross-build; native D3D12 malformed-config recovery screen. Real cold
WSL/service startup was deliberately not run against the user's active services.
The automatic supervisor path is Windows-only; ordinary backend-connection mode
continues to work without a startup config.

## Remaining scoped desktop work

- [x] Shared system tray, native alerts, sound/pause preferences and close-to-tray.
- [x] Themed Windows titlebar through supported Rune custom-frame APIs.
- [x] Independent main/detached window bounds and maximize persistence.
- [x] Windows taskbar identity and managed shortcut integration.
- [x] Shared separate-thread-window ownership, reopen/refocus and context action.
- [x] Save for Later, persistent filter and mouse/keyboard context actions.
- [x] Manual per-thread/project read/unread and global read actions.
- [x] Upload storage usage, backend draft-reference protection and safe cleanup.
- [x] Shared live snapshot transport across native windows.

Every completed feature is tested and committed separately. OS behavior not
exercised on the available Windows host must remain explicitly unverified.

## Themed Windows chrome

Use Rune `App::titlebar(Titlebar::new(38.0))`, not a bare borderless window.
`window_chrome.rs` matches Electron's ground/brand/status strip, reserves live
`Cx::chrome_insets()`, sets themed caption symbols and uses a native drag region.
Rune retains the real minimize/maximize/restore/close controls and native frame
hit tests. Built-in Close follows the existing draft-flush/defer policy. Confirmed
fullscreen hides the strip; high-contrast colors override the normal palette.
Non-Windows platforms retain native decoration. `--native-chrome` is a Windows
fallback; no subclass, raw HWND hook or dependency patch is added.

Deliberate visual difference: Rune fixes caption cells at 46 points with Windows
glyphs and its own close-hover red; Electron uses 42px/Lucide/#c52b3b. Exact
caption skinning is not publicly configurable without an upstream extension.
The optional Electron local-app-preview action is not part of these controls.

Verified on Windows 10 build 19045: real caption hit tests (including native
HTMAXBUTTON and resize band), UI Automation Maximize/Restore and updated labels,
minimize/restore and WM_CLOSE. D3D12 checks cover the 38-point strip, light theme,
fractional rendering scale, app-modal caption presence and native fallback. Unit
tests cover fullscreen layout and restoration. Windows 11 Snap-hover, Aero Snap
gestures, Alt+Space interaction, mixed-monitor DPI changes and screen-reader
speech remain unverified. Both main and detached windows have a 430×400-point
minimum. See Window placement for verification at Snap-sized widths.

## Separate conversation windows

The earlier native detach feature is retained, not reimplemented. Electron's
`thread-windows.cjs` and header/sidebar UI entry points were inspected. The native
registry is now shared by main and detached windows: a request for an existing
thread refocuses/restores its window instead of attempting a duplicate key. If
that window navigated elsewhere, its original requested conversation is selected
again. New windows use Electron's 960x800 initial size, their own retained tree,
polling, focus, editor and reading state. Header actions work from detached
windows too; a sidebar right-click/keyboard context action opens a background
thread without changing the main selection. Only validated thread metadata is
accepted, never arbitrary window URLs/options. Existing guarded draft flush,
cross-window conflicts and close behavior remain intact.

Native GPU fixtures verify cross-window reuse, guarded close/reopen and sidebar
context-menu opening, alongside the existing independent draft/finder checks.
On Windows, reopening a minimized thread restored the same HWND without
creating a duplicate. The placement probe uses UI Automation and GetForegroundWindow
to verify the restored editor has keyboard focus. Leaving a window cancels partial
Ctrl+P and double-Space chords. The drawer routes Ctrl+K, Ctrl+Shift+K and Ctrl+Tab
through the desktop search handler; Escape returns to the current layout's opener.
The probe writes Unicode to a disposable draft via UI Automation ValuePattern,
selects a substring using TextPattern character ranges, and checks selection
after restoring the window. It does not touch the Windows clipboard.

Rune runtime tests use a memory clipboard for copy/cut, multiline paste and
select-all in the compact, expanded and Vim Insert editors. Synthetic IME tests
verify that search shortcuts don't steal composition, candidate navigation
doesn't change the selected result and commit replaces the selection once.
Real input methods, system clipboard interoperability and screen-reader speech
still need hands-on checks.

Unlike Electron's
main-window-close teardown, closing one native window intentionally leaves other
native conversation windows alive, preserving the established native contract.

## Native Windows tray and notifications

One native Rune tray and one transition model are shared across windows. It
shows working/attention/unread counts and opens listed conversations; primary
click restores a live application window. Source-equivalent transition rules
rebase on startup/new sessions/reconnect, suppress the focused conversation and
already-read responses, require attention capability for input/permission, and
coalesce simultaneous updates. It never sends prompts or answers permissions.

WinRT toasts use the separate `ThreadDeck.Rust` sender identity, escaped XML,
click-to-conversation callbacks and asynchronous failure reporting. Rust shortcut
installation registers only this identity, never Electron's settings. Native
preferences persist in `desktop.json`: pause, completion/attention alerts, sound
and close-to-tray. Closing hides the primary window only after draft flush and
only with a registered tray host. Tray or settings Quit gathers successful
flushes from every open window before quitting; conflicts keep the app open.

Verified: transition/capability/preference unit tests; native D3D12 preference
write/restart; an actual Windows tray registered; WinRT accepted a silent offline
verification toast; actual WM_CLOSE hid the app without exiting and UI Automation
opened its preferences and invoked guarded Quit. Tests used only a synthetic
loopback backend. Windows notification policy/Focus Assist may suppress display;
visible toast rendering, click navigation and sound still require a human check.
Native alerts/tray are Windows-only in this build. Headless fixtures deliberately
do not create tray icons or emit notifications. `--desktop-self-test` explicitly
tests the native APIs without loading config, services or agent conversations.

## Upload storage

Native settings expose backend usage/budget, file count, reclaimable and protected
bytes through the existing GET `/api/chat/storage`. Cleanup is a separate explicit
confirmation and sends one POST `/api/chat/storage/clean`; uncertain completion
blocks another cleanup until a successful read-only refresh. Errors and progress
are accessible; Escape/Close preserve drafts. No local attachment path is deleted.

Native attachment protection now uses the existing backend `files/drafts` owner
API. A unique durable upload guard is allocated before transmitting bytes; the
backend creates the file and its guard in one transaction. After a saved draft
or delivery-journal owner is acknowledged, the temporary guard can be released.
The private `upload-references` journal keeps owner identity/intents across
process restarts. Namespaced owners never replace Electron's draft registrations.

Startup and periodic background synchronization cover all saved drafts and
delivery journals, not just the selected conversation. Per-draft OS locks match
the draft compare-and-swap boundary; the broker is serialized across processes.
Attachment saves/removals and submission consumption request an earlier sync.
Only reference-registration requests are idempotently retried, never uploads or
agent prompts. Empty acknowledged owners are released after local references
disappear. Backend's normal grace period still applies after release.

Cleanup first flushes this window's drafts and acknowledges protection for saved
references (including other windows' persisted work). It no longer requires
removing all attachments. Conflicting/unreadable drafts, in-progress uploads or
failed reference acknowledgement block cleanup; protection errors are announced
in the composer. Restored files still require reattachment before Send: reference
registration does not claim a missing payload has become available again.

Conservative exception: interrupted uploads whose file ID was never acknowledged,
or acknowledged uploads never saved/explicitly removed before a crash, retain
their guard rather than guessing they are unused. Automatic orphan reclamation
is not implemented. Existing files cannot be retroactively recovered if another
client already removed them before the first successful protection sync.

Verified: Rust accounting/owner-transfer/journal/failed-ack/corrupt-record tests;
real SQLite UploadStore tests showing another client's cleanup preserves upload,
draft, delivery and submitted references; Windows D3D12 fixtures for guarded
uploads, transfer, unloaded-draft startup, removal, unavailable protection,
uncertain upload and cleanup acknowledgement. All use synthetic local backends.

## Save for Later

Sidebar context menus offer Save for later / Remove from Later, also available
with Shift+F10. A Later filter and row label expose saved conversations without
changing read receipts, Catch Up review marks, pins or backend metadata. The
existing thread-ID identity is globally unique for linked Discord conversations.
Entries persist in Rust-owned `later.json`, independent of Electron storage.
Locked single-key updates preserve concurrent writes from other processes;
native windows share live state and reload external changes on focus.

Verified: independent bookkeeping/shared-state unit test and the existing locked
set concurrency test; native D3D12 save/filter/restart/keyboard-remove fixtures.
All actions use synthetic conversation metadata and send no agent work.

## Manual read/unread

Thread context menus expose Mark as read/unread, with valid enabled states.
Project-group context menus (right-click or Shift+F10) expose whole-project
read/unread, including filtered-out threads. Global Mark all responses read also
clears manual overrides. State grouping does not pretend a mixed group is a
project. Manual unread is a separate persisted set in `manual-unread.json`:
timestamps remain monotonic and Catch Up review marks remain independent.

Marking the currently visible conversation unread defers automatic read evidence
in every window. Explicit reopening resumes ordinary loaded/fresh/visible/tail
evidence checks; merely focusing an existing window does not clear the marker.
Native windows share manual overrides and monotonic receipts, with external
process reload on focus. Failed preference/receipt writes are surfaced rather
than silently acknowledged. Reading still never sends agent work.

Verified: deferral/monotonic-receipt unit test; Windows D3D12 visible-thread unread,
restart/re-entry, keyboard project read and global read of filtered-out threads.

## Window placement

Rune's supported `on_placement` and `window_placement` APIs retain physical
position/content size, display scale and the OS's normal restore bounds. Main and
each detached thread use independent Rust-owned `window-placements/*.json` files.
Updates are debounced, locked and atomically replaced; close/quit samples and
flushes the latest available placement. Minimized/fullscreen frames do not
overwrite the previous normal/maximized state, so restart always opens visibly.
On Windows the main window initially opens at the primary work area's upper
left, 430 logical points wide and as tall as the work area, matching Electron's
`mobileBounds`. A valid saved placement takes precedence. Before showing the
window, Rune reports the connected displays; the app fits the saved normal frame
to the display with the greatest overlap, falling back to the primary display.
Scale changes apply to the content size and monitor-local offsets. Invalid files
use first-launch defaults. Scripted captures/demo mode ignore placement files.

Verified on Windows 10: normal bounds across process restart, detached close/reopen
without changing main geometry, maximized restart, minimize safety, restoring the
normal frame after maximizing, off-screen recovery and corrupt-file fallback.
`scripts/verify-window-state.mjs` exercised two 1920×1080 displays at 96 DPI,
430×1040 first launch, 960/640/480-pixel resize zones with reachable navigation
and Send actions, and a simulated DPI change using a disposable saved frame.
Physical mixed-DPI movement, hot-unplug and actual Snap gestures remain manual.

## Windows taskbar identity

The native process sets and reads back `ThreadDeck.Rust` through the documented
Windows Shell AppUserModelID APIs before any window opens. This matches the toast
sender identity and installer registry entry. Rune's app_id covers Linux only;
Windows FFI is confined to the small `native-windows` safe adapter, preserving
the application's `forbid(unsafe_code)`. No HWND subclass or Electron dependency
is added.

Rust shortcut setup uses identity-only native mode to persist/read back the
AppUserModelID through IShellLink/IPropertyStore. It refuses unmanaged descriptions,
foreign targets and application/service arguments. The installer verifies an
embedded capability marker before invoking this mode, so an older GUI build is
never accidentally started as an installer helper. It waits for actual process
exit (PowerShell does not synchronously await GUI-subsystem executables).

Verified using temporary links only: process identity, Windows Shell readback of
persisted link identity, unchanged target/arguments/working directory, refusal of
unmanaged/foreign-target links and rejection of startup flags. No actual Desktop
or Start menu links were changed during tests. Existing installed builds/links
are not silently upgraded; install a current build to adopt this identity. Visual
taskbar pin/group appearance remains a human OS check.

## Shared live snapshots

One process/port-scoped subscriber hub owns the read-only `/api/events` SSE
connection. Main and detached windows consume independent versions of its latest
snapshot, including cached inventory for new subscribers. Closing the main window
does not stop a remaining detached subscriber; dropping the last subscriber ends
the weak-owned worker. Chat-history cursors and editors remain window-local.

The bounded UTF-8/SSE/HTTP chunk decoder handles fragmented frames, CRLF,
heartbeats and multiline data. Only the fixed loopback backend port is contacted;
redirects, oversized frames and unsupported encodings are rejected. Failed live
streams use shared ten-second read-only HTTP reconciliation and bounded reconnect
backoff; explicit Refresh requests are coalesced by the same worker. Live updates
do not create prompts, repeat mutations, or mark conversations read by themselves.

Verified: SSE fragmentation/chunk-finalization and subscriber ownership tests;
Windows D3D12 captures prove a single SSE connection and no per-window duplicate
inventory GETs, updates in both windows, continued updates after main close,
one-shot explicit Refresh and HTTP recovery after stream interruption. The full
synthetic native chat suite also passes with HTTP-only fixture backends.
