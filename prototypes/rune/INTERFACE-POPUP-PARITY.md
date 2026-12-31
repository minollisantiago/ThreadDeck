# Interface customization popup

## Reference and measured values

The reference is the Electron desktop popup in the supplied screenshot, not a
new settings design. Source: `src/components/header-controls.tsx`,
`appearance-settings.tsx`, `notification-settings.tsx`, `profile-controls.css`,
`src/hooks/use-dock-popover.ts`, and the shared button/tooltip styles.

`scripts/capture-interface-reference.mjs` captures the production renderer with
synthetic desktop preferences in dark, light, paused and constrained states.
Computed values and actual rendered fonts are written to
`/tmp/opencode/interface-reference-measurements.json`. It uses the existing
isolated static test server; all API calls are intercepted, and no real desktop
preferences are changed.

At 1440×940, 100% scale, with Calendar enabled:

| Part | Electron and native bounds (logical pixels) |
| --- | --- |
| Popup | x82 y215, 380×594 |
| Header | x83 y216, 378×68 |
| Interface section | x101 y284, 342×157 |
| Notifications section | x101 y461, 342×264 |
| First switch track | x411 y522, 32×19 |
| Footer | x101 y743, 342×47 |

- Surface, text, muted text and rules come from the active appearance tokens.
  Border is 25% muted mixed with surface; radius 15px; shadow 0/14/45px at 33%.
- Header: 18px padding, 17px Settings glyph, 13px title, 32px close target.
- Section labels: 10px/15px, weight 500, 1.5px letter spacing, uppercase.
  Fields: 10px/15px. Switch labels: 11px/16.5px.
- Swatches: 23×23px, radius 6px, 7px gaps. Selected accent uses a 1px outline
  at 2px offset, not a thick inset border. Backgrounds use diagonal source
  ground/surface colors and selected inner border.
- Switches: 43px rows, 32×19px tracks, 11px knobs, immediate checked changes.
  Pausing disables completion, attention and sound controls without losing
  their saved values; their tracks use 45% opacity.
- Footer retains GitHub and Keyboard shortcuts. The actual production Keyboard
  glyph is 20px despite the general footer SVG rule being 13px.
- The production popup itself has no entry/exit animation. Footer hover uses
  the measured 150ms material easing. Swatch/background state changes retain
  the source layout. Tooltips use the shared source look above popup controls.
- Both sides actually render JetBrains Mono Regular. Native tracking compensates
  for Chromium's measured hinted advances at 11px and 13px; rasterization can
  still differ between the two rendering engines.

In short windows the popup keeps the cog's actual bottom edge, including rail
overflow, and scrolls its body independently of the fixed header. At 1120×680
with Calendar enabled the measured popup is x82 y12, 380×582, with a 512px body.

## Behavior and safety

The five switches use the existing process-wide native desktop preferences and
atomic persistence. They never change Electron preferences or send backend
settings requests. Close to tray remains disabled until Windows has actually
registered the native tray; isolated screenshots intentionally have no tray.
That disabled track differs from the supplied running-Electron screenshot.

Native-only diagnostics, streaming replay, refresh, upload storage and desktop
quit controls are preserved under the profile menu's **Native client** group,
not appended to the Electron-style interface popup. Theme mode remains on the
rail; this popup selects accent and background for the active mode.

Existing modal keyboard protection is retained: Tab stays inside, Escape and
outside click dismiss, focus returns to the settings trigger, and hidden
search/composer actions cannot execute. Pointer opening does not force a
keyboard focus ring; keyboard focus remains visible. GitHub requires an explicit
click and uses the fixed first-party repository URL.

## Verification

- Scoped workspace: **202 tests passed** (195 application plus 7 companion
  tests), excluding unrelated unfinished Vim/research changes.
- `scripts/verify-interface-popup.mjs`: **32 Windows/DX12 hardware scenarios**:
  exact bounds in both modes, every accent and background, native switch writes,
  pause guards, unavailable tray, preference persistence across processes, load
  errors, focus, keyboard guards, tooltips, close/Escape/outside dismissal,
  shortcuts handoff, constrained scrolling and 125% scale.
- Rail **33**, Calendar **28**, schedules **21**, selected-proposal content
  **24** hardware regression scenarios passed; search workspace acceptance passed.
- No backend mutations, real prompts, uploads, collection or external app launches
  occurred. Preference writes were limited to temporary verification state.

The broad native suite was not rerun. Its older pending history-paging issue,
human screen-reader acceptance, mixed-monitor checks and real microphone/coding
acceptance are not resolved by this UI pass.
