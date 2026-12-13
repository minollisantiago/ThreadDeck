# Thread sidebar — visual parity pass

Scope: the Threads sidebar only. Proposals, schedules and Calendar are not being
redesigned; the earlier autonomous Rust feature work remains paused.

Reference: the production Electron renderer (`src/App.tsx`, `styles.css`,
`chat/workspace.css`, `chat/rounded-workspace.css`, `dark-card-contrast.css`,
`components/thread-options.tsx`, `components/project-activity.css`). Captured with
the desktop bridge fixture, identical synthetic session data, 1440×940 viewport
and 1× scale. Both render JetBrains Mono; Chromium and Rune glyph rasterization
and fractional advances still differ. This is not a pixel-identical claim.

## Changes

- Summary counts inherit their pill ink and 11px size, with 600-weight numbers.
  Light mode uses the existing contrast-safe pill tokens, not a dark-mode wash.
- Advanced search, new thread and discovery share the summary row: 30px targets,
  16px Lucide masks, 4px gaps. Discovery no longer occupies the permanent rail.
- Collapse/expand, mark all read and grouping occupy the project-caption row:
  30px targets, 3px gaps. Grouping opens a compact 160px two-choice popup, restores
  focus and closes after selection instead of presenting a large preferences dialog.
- Dark project groups have no enclosing border, including Charcoal/Midnight/
  Graphite. Light-mode borders remain, as in Electron.
- Project headers include a reserved working-activity slot, its 1.3s diagonal
  matrix wave, session/attention/unread counts and a separate project-create button.
- Connector decorations have stable identities and instant geometry/presence:
  collapse/reopen must not recycle an unrelated element's horizontal position.
- Row pin and valid Discord-link controls are present, with independent targets
  rather than nested buttons. Pinning never navigates or changes the active draft.
- Heading tracking, caption tracking, footer search affordance and Original's
  shared 15% divider token follow the current Electron styles.

## Verification

`cargo test --manifest-path prototypes/rune/Cargo.toml --workspace --locked`
includes focused runtime checks for typography, toolbar geometry, repeated
connector remounts, grouping and pin isolation. Connector assertions compare
presented and target rectangles over intermediate frames, not a generic `moving`
flag that also includes colour tracks.

`bash prototypes/rune/build-windows.sh` builds the native Windows artifacts.

`python3 prototypes/rune/scripts/verify-thread-sidebar.py` runs a separate hardware
executable against a synthetic loopback backend and temporary Windows state. It
captures Original/Charcoal/light, grouping, collapse/reopen, pinning, discovery,
mark-all-read under a Working filter and 125% scaling. Every backend mutation is
refused and recorded; acceptance requires none. Temporary executables/state are
removed after the run. `--baseline` captures the previously published preview.

The existing broad verifier's mark-all-read fixture now targets the visible
toolbar button rather than the removed preferences-dialog entry. Its earlier
uncommitted Vim additions are preserved. The ~40-minute complete native suite
was not rerun for this scoped visual pass; its prior history-paging failure is
not reclassified as passing.

## Remaining review

- Review against real, dense user projects and longer names, not only fixtures.
- Chromium versus Rune font shaping and popup hover/focus details still merit
  human comparison. The project unread pill is a separate mark-project-read
  control, not part of the collapse target.
- Do not silently replace the published desktop checkpoint. Install this visual
  pass only after the user requests it, excluding unrelated unfinished Vim work.
