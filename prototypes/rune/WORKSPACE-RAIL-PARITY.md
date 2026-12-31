# Workspace rail parity

## Production reference

Measured `src/chat/workspace-rail.tsx`, `rounded-workspace.css`,
`sidebar-toggle.tsx`, `components/ui/tooltip.tsx`, `styles.css` and the actual
desktop capability from `electron/preload.cjs` in both themes. Run
`scripts/capture-rail-reference.mjs` against the existing renderer to reproduce
the screenshots and `/tmp/opencode/rail-reference-measurements.json`.

- Brand, sidebar toggle, Catch Up, divider, Threads, Schedules, Proposals,
  enabled Calendar; bottom-aligned Plugins, theme, interface controls,
  experimental preview, profile. Published search remains reachable through
  Ctrl+K and the Published messages scope, not an extra rail icon.
- 64px rail, 36px controls, 20px icons, 20px main gaps and 14px section gaps.
  The border contributes to the measured padding. The bottom spacer implements
  auto margin without introducing a second gap in a crowded window.
- Vector glyphs use the production Lucide paths and custom sidebar-toggle path.
  `scripts/build-rail-icons.mjs` regenerates them from the existing dependency.
- Right-side tooltips use the source surface, border, shadow, 6px radius,
  11px/18.7px typography, 8px/12px CSS padding and arrow. Rune's help padding
  includes the border. Tracking compensates for measured unhinted mono advances.
- The production tooltips have **no fade, scale or slide animation**:
  computed animation is `none`, transition duration is `0s`, and
  `getAnimations()` is empty during entry and exit. They appear after 350ms;
  moving between controls within the 300ms warm interval opens immediately.
  Catch Up and theme/settings controls retain their measured 150ms CSS-style
  hover transitions. Other rail controls update immediately. Reduced motion
  disables animation without removing tooltip access.
- Keyboard focus reveals help; Escape, presses and leaving dismiss it. Styled
  help is scoped to rail hover/focus, with the shared warm interval retained.

## Boundaries

The experimental local-app-preview icon matches the Electron desktop rail, but
its browser engine is **not implemented** in Rust. Activating it shows an
explicit availability dialog; it never starts a browser, service or backend
operation. The dialog traps focus, returns focus on close, and blocks hidden
composer/search shortcuts. This is presentation parity, not preview-engine parity.

Existing navigation, collection review, uncertain-outcome protections, drafts
and backend request handlers remain unchanged. No automatic prompt, upload,
collection or settings retry is added. Unfinished Vim and research edits are
excluded from the scoped preview source and executable.

## Verification

- Scoped workspace: **195 tests passed** (188 application tests plus 7 companion
  tests), using committed Vim source rather than unrelated unfinished edits.
- `scripts/verify-workspace-rail.mjs`: **33 Windows/DX12 hardware scenarios**:
  source geometry in both themes, all twelve hover targets, tooltip width,
  delay, warm traversal/re-entry/expiry, dismissal, keyboard access, optional
  Calendar, collapsed sidebar, preview disclosure and keyboard guards, short
  viewport and 125% scale; zero backend mutations, prompts or uploads.
- Search workspace acceptance passed, including hidden-sidebar Ctrl+K access.
- Calendar **28**, schedules **21**, selected-proposal content **24**, and
  proposal-sidebar **18** Windows regression scenarios passed.
- Compare the captured Electron/native rail screenshots, not unrelated document
  empty states. Native text rasterization can differ slightly from Chromium.

Full replacement acceptance (including human screen-reader, mixed-monitor and
real microphone/coding checks) is not established by these focused suites.
