# ThreadDeck Rust: custom Windows chrome feasibility

Design/research only, 2026-12-11. Starting baseline: `693243d9f2ff2336c6e1675af91d29a6de018d6f`.
This task changed only this research note: no product code, dependencies,
binaries, shortcuts or running windows were changed by this task.
This is separate from the parent desktop-parity pass; it does not authorize its
implementation or duplicate startup/tray/window-persistence work.

## 1. Outcome

**Yes: the pinned Rune version already supports a custom Windows title bar,
including Rune-drawn caption buttons and native window-manager behavior.** No
Electron, WebView, renderer migration or new Win32 subclass is needed for the
normal approach. ThreadDeck does not currently enable this option. [R1,R2]

Recommendation: use `App::titlebar(Titlebar::new(38.0))`, retain Rune's caption
controls, draw the themed brand/drag strip, reserve `Cx::chrome_insets()` and set
`Cx::caption_color(...)`. This can deliver functional/themed parity through the
existing safe API. **Exact Electron styling is a separate, bounded framework-skin
extension:** Rune fixes controls at 46 points wide with 10-device-scaled-pixel
Windows glyphs and its own hover/Close colors; Electron uses 42-pixel cells,
13-pixel Lucide glyphs and different hover colors. [R1,R3]

Do not choose `.borderless(true)` or replace the controls with ordinary app
buttons merely to match those pixels: that unnecessarily gives up framework
behavior. This is source-verified feasibility, not an implementation or a
runtime-tested chrome change.

## 2. What Electron actually does

The inspected files match the current original Electron checkout byte-for-byte;
the original checkout was read only.

- `electron/main.cjs:115–120,155–158`: main and detached `BrowserWindow`s use
  **`frame: false`**, not a colored native title bar or `titleBarOverlay`.
- `src/components/desktop-titlebar.tsx:29–51`: React draws the brand, status and
  ordinary accessible buttons. The optional app-preview button is a separate
  action, not a fourth Windows caption action.
- `electron/app-chrome.css:3–12`: 38 CSS-pixel bar, `--ground` background,
  `--muted` foreground, 14-pixel brand, 10-pixel title, 8-pixel status;
  42-pixel-wide controls and 13-pixel Lucide glyphs. Normal hover uses
  `--hover`/`--text`; Close hover uses `#c52b3b`/white.
- `.desktop-drag` has `-webkit-app-region: drag`; controls explicitly use
  `no-drag`. These are Chromium behaviors, not transferable Rune style flags.
  Electron documents that drag regions ignore pointer events. [E1]
- `electron/preload.cjs:74–78`, `electron/main.cjs:152–153,185–191`: buttons call
  sender-window minimize/toggle-maximize/close; maximize state comes back from
  actual window events. Close invokes the normal close path, including existing
  window-state/tray handling at `electron/main.cjs:206–210`.
- `src/chat/rounded-workspace.css:25–40` offsets the sidebar drawer by the title
  bar height. Equivalent Rust layout needs one reserved strip and correctly
  offset workspace overlays, rather than a bar painted over the transcript.

Important distinction: Electron also offers system-drawn overlay caption buttons,
but this app is not currently using that alternative. [E2]

## 3. What the pinned Rune stack already provides

`prototypes/rune/Cargo.toml:8–9,20–24` pins Rune, rune-kit and patched winit to
`f9a9ae8529d7eea8ac55142365184d08aee92413`; vendored winit identifies as 0.30.13.
The current `main.rs::application` factory creates ordinary windows and is reused
for detached threads. Its existing focus and draft-flushing close/quit hooks
should remain the owners of their policy. The parent may edit this factory
during its separate pass; no change to it is made as part of this research.

| Requirement | Existing API/source and consequence |
| --- | --- |
| Custom titlebar | `App::titlebar(Titlebar::new(height))`; `WindowSpec::titlebar(...)` also exists. This is an App option, **not an AppSpec field**. Create-time setup installs the frame before showing it. [R1,R2] |
| Caption-safe layout | `Cx::chrome_insets()` gives reserved leading/trailing areas; `Cx::caption_color(color)` sets symbol color; `Cx::titlebar_height` / `set_titlebar` can update the configured band. [R1,R4] |
| Drag and resize | `El::window_drag()` / `no_window_drag()`; interactive children keep presses. `Tx::drag_window()` / `drag_resize_window(edge)` are available, but the usual titlebar needs only declarative regions. [R5,R6] |
| Window actions/state | `Tx::minimize()`, `toggle_maximized()`; reactive `Cx::is_maximized()` / `is_full_screen()` and handler-side `Tx::window_maximized()`. No new dedicated maximize callback is necessary for the view. [R4,R6] |
| Native Windows semantics | Rune retains normal window styles and implements caption removal, native resize/caption hits, `HTMAXBUTTON`, capture/cancel, system commands, window menu, maximized work-area sizing and DPI corrections. Reuse this code instead of rebuilding it in ThreadDeck. [R2] |
| Accessible controls | Built-in controls have localized Button names, Restore/Maximize state and assistive activation; caption elements remain reachable above Rune modal overlays. They are intentionally **not Tab-focusable**. Verify native/system-menu keyboard access rather than assuming web-button focus behavior. [R3] |
| Close safety | Built-in Close uses the user-close request path. **`Tx::close_window()` bypasses `App::on_close_request`**; the equivalent `request_user_close` helper is crate-private. A hand-built X wired to `close_window()` would bypass ThreadDeck's draft-flush/defer guard. [R3,R6] |
| Escape hatch | `WindowHandle::with_raw_handle` exists, but an additional HWND subclass risks conflicting with Rune's frame, DPI and lifecycle handlers. It is unnecessary for the recommended mode. [R7] |

The client already enables Rune's accessibility feature and has
`#![forbid(unsafe_code)]`. The recommended public-API integration preserves that
boundary; unsafe native frame code stays inside the framework. Rune's normal
titlebar mode is explicitly preferred over bare `WindowOptions::borderless`
when resize edges, Snap and system menus are required. [R2,R8]

Custom-titlebar setup also detaches Rune's native Win32 menu bar
(`window/host/create/mod.rs:115–125`). Any native menu work from the parent pass
needs an explicit integration check; the caption system menu is a different
mechanism and is retained.

For exact styling, prefer a bounded Rune caption-style extension that changes
width/glyph/hover paint **together with** its layout/hit-test geometry, while
retaining the existing native behavior, modal exemption and close semantics.
There is currently no ordinary public per-button skin or arbitrary native
caption-role registration API. `Titlebar::controls(false)` is supported, but
ordinary replacement widgets do not automatically acquire maximize-hover Snap
semantics or the guarded user-close action. [R1–R3,R6]

## 4. Platform constraints and options

### A. Fully app-drawn strip — closest visual match

Keep the GPU surface opaque. Draw the strip and glyphs with the existing native
theme tokens and icon pipeline; custom chrome does not inherently require a
transparent/layered whole window. Delegate moving, resizing, maximize and minimize
to the OS instead of simulating them with per-frame position/size updates.

Removing standard chrome means the platform integration must preserve caption
hit testing and resizing. Microsoft documents `WM_NCCALCSIZE`, `WM_NCHITTEST`
and `DwmDefWindowProc` as the relevant custom-frame mechanisms. Do not blindly
copy its historical Vista sample or assume arbitrary frameless styles preserve
modern shadows, taskbar work-area bounds and resize behavior. Rune already owns
the relevant Windows integration in its normal custom-titlebar mode. [W1,R2]

### B. System caption controls with themed/extended content — lower visual fidelity

Windows App SDK can extend content into the title bar while the system retains
caption controls. This reduces how much caption behavior the app owns, but it
does not provide arbitrary Lucide glyphs, 42-pixel control geometry or a fully
custom Close hover treatment. Its documentation notes Windows 10 color limits;
SDK adoption also needs separate dependency/build feasibility work. It is not a
drop-in Rune property and does not justify migrating the renderer to WinUI. [W3]

Plain DWM caption/text/border colors are an even narrower fallback: documented
color attributes are supported from Windows 11 build 22000, and do not themselves
implement app-defined controls or drag regions. [W4]

### Windows 10 versus Windows 11

A read-only PowerShell query returned `10.0.19045.0`, identifying the available
host as Windows 10 22H2. This is not a check of its patch level. Windows 11
Snap-layout hover behavior cannot be validated on this host. [W7]

For Windows 11, a visually correct custom maximize button is insufficient:
Microsoft specifies `WM_NCHITTEST` returning `HTMAXBUTTON` for its region to
support the hover Snap menu. This requires correct non-client mouse handling as
well as a drawn button; avoid double-firing native and Rune click actions.
Rune's retained controls already implement this native hit path; this finding
does not establish that it works on a Windows 11 host in this project yet. [W2,R2]

The current baseline Rust minimum sizes (1080 wide main, 680 detached) also
conflict with many Snap zones: Microsoft recommends a minimum width at most
500 effective pixels, preferably 330 or less. Narrow-window remediation belongs
to its own layout scope; chrome cannot solve it by itself. [W2]

## 5. Proposed integration contract

```text
ThreadDeck chrome presentation (theme, labels, glyphs)
                    |
      existing Rune titlebar/caption capability
      + authoritative per-window state
                    |
       pinned winit / Windows backend
                    |
    Windows move/resize/caption/system menu

Close action ---> existing close-request policy ---> draft flush / desktop policy
```

These are future integration responsibilities, not changes made in this task:

1. **Create-time opt-in and fallback.** Select native versus custom chrome before
   showing a window, preventing a flash of both title bars. Apply independently
   to main and detached windows; retain native chrome on unsupported platforms.
2. **Authoritative state.** Use observed maximize/restore/focus/scale state, not an
   optimistic Boolean updated only by button clicks. Win+Arrow, title-bar double
   clicks and system commands must update the label and glyph too.
3. **One hit-test geometry source.** Use Rune's declarative drag regions and its
   caption insets/native hit testing, including its DPI conversion. If a future
   skin changes button widths, update the existing framework geometry and painter
   together. Do not layer hard-coded screen-space hit rectangles over it. [R2–R5,W3]
4. **Windows behavior first.** Preserve edge/corner resizing, drag-to-snap,
   restore-drag from maximized state, double-click maximize/restore, right-click
   system menu, Alt+Space, Alt+F4 and Win+Arrow. Add Windows 11 maximize-hover Snap
   support as a separate acceptance gate, not an inferred property. [W1,W2,W5]
5. **Close is policy, not process exit.** Route the custom X and system close
   through the existing draft-safe close-request callback. The parent desktop
   owner supplies tray/persistence semantics; this feature must not replace
   them or send a model request.
6. **Presentation.** Use Electron's 38 logical-pixel strip with Rune's existing
   46-point-wide controls first; reserve the reported insets, not `3 * 42`.
   Reuse native theme tokens for the background and caption symbol color, truncate
   title/status before controls and keep the controls visible. If strict visual
   equivalence is required, separately add the bounded framework skin for
   42-pixel/Lucide/hover parity. Do not add Mica, transparency or new tools.

## 6. UX and accessibility obligations

- Name each control (Minimize window, Maximize window / Restore window, Close
  window), expose Button/Invoke semantics, and verify real Windows UI Automation
  invocation. Drawing a glyph or passing Rune tree tests is not enough. [W6]
- Keep keyboard operation and a usable system-menu route. Rune caption buttons
  use non-client/native-style mouse interaction and are not Tab stops; test
  Alt+Space, Alt+F4 and UIA Invoke. If an exact custom widget design makes them
  focusable, it must supply visible unclipped focus and a coherent traversal
  order. Decorative glyphs should not be duplicate screen-reader nodes. Avoid
  new global shortcuts that conflict with the editor. [R3]
- Keep caption controls outside drag regions. Native non-client maximize
  hit-testing must still agree with the accessible clickable rectangle. [E1,W6]
- Support rest/hover/pressed/active/inactive states. Distinguish inactive windows;
  adapt to high-contrast system colors and text scaling, not only the app's
  dark/light preference. Electron's exact palette is not a reason to break these
  accommodations. [W3,W5]
- Preserve top-edge reachability when maximized; controls may not be inset behind
  a decorative resize margin. Recheck touch targets at display/text scaling.
- Rune's built-in caption layer explicitly remains reachable above in-app modal
  overlays; retain this advantage. A custom replacement within the application
  tree can accidentally lose it. Test model pickers, previews and conflict
  dialogs anyway. Native owner-modal file dialogs are a separate OS-managed
  case; do not bypass their modality. [R3]
- Keep the real OS window title meaningful for task switching and assistive
  technology, even when the app draws a different short brand/title string.

## 7. Validation and decision gates — not yet executed

| Gate | Required evidence |
| --- | --- |
| Framework capability | Core support verified in the pinned source. Decide whether Rune's stock caption geometry is sufficient or exact styling warrants a separate skin extension. |
| Visual | Whole-window captures, not just GPU client-area snapshots: dark/light, active/inactive, pressed/focused, long titles, main/detached, normal/maximized. |
| Windows interaction | Move/resize all edges, double-click, right-click/system menu, keyboard commands, Snap/restore, taskbar and auto-hide taskbar, multiple monitors including negative screen coordinates. |
| DPI/accessibility | 100/125/150/200% and mixed-DPI monitor changes, text scaling, contrast themes, Narrator or NVDA and UIA Invoke with correct control bounds. |
| Safety/integration | Unsaved/conflicting drafts, pending delivery, storage errors, normal Close versus Quit and parent-provided tray policy; no bypass of existing close safeguards. |
| Windows 11 | Separate real Windows 11 run for maximize-hover Snap layouts, DWM borders/corners and work-area behavior. |
| Fallback | Native chrome remains usable when custom chrome is unsupported or disabled. |

Most risky native behavior is already provided by Rune; **integrating it is much
smaller than writing a new window frame**. Remaining risk is correct application
layout/close-policy integration and platform validation. Exact pixel styling has
a separate framework-maintenance cost. A hand-built replacement can look more
faithful while silently losing Snap, system menus or close safeguards. No build,
OS interaction, UIA or new screenshot test was run for this design investigation.

## Sources

- **R1:** pinned Rune [titlebar API](https://github.com/anomalyco/rune/blob/f9a9ae8529d7eea8ac55142365184d08aee92413/crates/rune/src/window/titlebar.rs), lines 22–84; [App option](https://github.com/anomalyco/rune/blob/f9a9ae8529d7eea8ac55142365184d08aee92413/crates/rune/src/app/options.rs), lines 200–205.
- **R2:** pinned Rune [Windows custom-frame implementation](https://github.com/anomalyco/rune/blob/f9a9ae8529d7eea8ac55142365184d08aee92413/crates/rune/src/platform/win32/frame.rs), lines 1–26,389–546,623–647; `crates/rune/src/window/host/create/mod.rs:115–125` installs it before show.
- **R3:** pinned Rune [caption painter and semantics](https://github.com/anomalyco/rune/blob/f9a9ae8529d7eea8ac55142365184d08aee92413/crates/rune/src/window/titlebar/caption.rs), lines 16–25,41–67,124–155,186–241.
- **R4:** pinned Rune [window Cx APIs](https://github.com/anomalyco/rune/blob/f9a9ae8529d7eea8ac55142365184d08aee92413/crates/rune/src/runtime/cx/window.rs), lines 148,257–304,431–459.
- **R5:** pinned Rune [drag regions](https://github.com/anomalyco/rune/blob/f9a9ae8529d7eea8ac55142365184d08aee92413/crates/rune/src/el/layout/pointer.rs), lines 39–79.
- **R6:** pinned Rune [window Tx APIs](https://github.com/anomalyco/rune/blob/f9a9ae8529d7eea8ac55142365184d08aee92413/crates/rune/src/el/tx/window.rs), lines 80–125,529–554,605–624.
- **R7:** pinned Rune [window handle](https://github.com/anomalyco/rune/blob/f9a9ae8529d7eea8ac55142365184d08aee92413/crates/rune/src/window/handle.rs), lines 659–665.
- **R8:** pinned Rune [window options](https://github.com/anomalyco/rune/blob/f9a9ae8529d7eea8ac55142365184d08aee92413/crates/rune/src/window/spec/options.rs), lines 21–83. Linux/macOS behavior is documented separately in R1; do not force Windows chrome across platforms.
- **E1:** Electron, [Custom window interactions](https://www.electronjs.org/docs/latest/tutorial/custom-window-interactions).
- **E2:** Electron, [Custom title bar](https://www.electronjs.org/docs/latest/tutorial/custom-title-bar).
- **W1:** Microsoft, [Custom window frame using DWM](https://learn.microsoft.com/en-us/windows/win32/dwm/customframe).
- **W2:** Microsoft, [Support Snap layouts for desktop apps](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu).
- **W3:** Microsoft, [Title bar customization](https://learn.microsoft.com/en-us/windows/apps/develop/title-bar).
- **W4:** Microsoft, [DWMWINDOWATTRIBUTE](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute).
- **W5:** Microsoft, [Windows app title bar design](https://learn.microsoft.com/en-us/windows/apps/design/basics/titlebar-design).
- **W6:** Microsoft, [UI Automation Button control type](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-supportbuttoncontroltype).
- **W7:** Microsoft, [Windows 10 release information](https://learn.microsoft.com/en-us/windows/release-health/release-information), build 19045 = 22H2.
- Product evidence: repository files/symbols cited above. Electron files were
  compared with the original checkout before writing this report. Rune public
  APIs and backend source were inspected in the local Cargo git checkout at the
  exact pinned revision, not inferred from latest online documentation. Parent
  work may change shared product files during this investigation; this report's
  only file is this research note.
