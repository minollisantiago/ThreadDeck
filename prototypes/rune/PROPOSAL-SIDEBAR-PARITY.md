# Proposal sidebar visual parity

Scope: the proposal browser, not the evidence/document pane, schedules or Calendar.
Reference: the production `src/proposals/sidebar.tsx` and `proposals.css`, shared
sidebar/filter styles, rounded workspace, and light/dark card-contrast styles.
Both renderers are compared with the same six synthetic proposals, two projects,
1440×940 desktop viewport and 1× scale.

## Measured reference values

| Element | Electron value |
| --- | --- |
| Sidebar | 430px wide, 14px corners, 16px inner padding + 1px outer border |
| Heading | Proposals, 20px/25px, weight 600, tracking -1.3px |
| Summary | inbox / in progress / projects; 11px matching coloured counts |
| Refresh | 30×30px target, outlined, on the summary row |
| Search | 396×40px, 13px type, Search icon, slash hint / clear button |
| Filters | one 40px row, 12px type, 8px gaps, text-width 2px underline |
| Caption | 11px, 17.05px tall; PROJECTS count left, proposal total right |
| Project heading | 52px tall, 14px padding, chevron/hash, proposal-count pill |
| Proposal row | 46px tall, 12px/19.8px title, no thread-action gutter |
| Status badge | 9px/12.6px, weight 500, 4px dot, 9px radius, 4px/7px padding |
| Review stamp | Clock icon; 9px type, 12px top / 16px bottom padding |

Dark project groups are borderless. Light cards use the exact lifted-surface,
neutral pill, selected-row and selected-marker tokens for all four light themes
and five palettes. Paint-only native borders reserve CSS's light card border-box
inset explicitly. Group connectors have stable identities; other groups may
reflow vertically, but connector x/width/height never fly in from an old position.

Search filters project/title/summary locally, keeps a clear affordance, and
supports slash focus and Escape clearing without taking slash from text input.
Filters/selection/collapse do not mutate proposals. Empty results offer Back to
inbox; initial/cached errors are visible in the sidebar. Refresh remains an
explicit guarded GET. Cached errors retain rows and existing backend write gates.
A hidden sidebar is no longer duplicated as a cramped 250px panel inside the
evidence document; the permanent rail restores it normally.

## Verification

- Rust workspace tests, including geometry, all status colours, light selection
  tokens, filter-independent counts and connector remounts.
- Native Windows build.
- `python3 prototypes/rune/scripts/verify-proposal-sidebar.py`: 18 isolated
  hardware scenarios for dark/light, all six filters, project search/clear,
  selection, empty recovery, collapse/reopen, initial/cached errors, hidden
  sidebar and 125% scale. Every backend mutation is refused and recorded;
  acceptance requires zero decisions, launches, prompts or uploads.
- `--baseline` captures the previous installed preview; `--write-fixture` exports
  identical data for the production Electron renderer.

## Deliberate boundaries

Unregistered-project evidence remains explicitly visible/read-only in native,
preserving the earlier safety behavior; Electron hides those entries. Summary
counts follow Electron's registered-project inventory. The footer keeps the
existing native local-time timestamp formatter, so its wording differs from
Chromium's `toLocaleString`; font rasterization also differs. Neither difference
is represented as pixel-identical parity. The evidence pane and all proposal
decision/delivery/reconciliation protections remain unchanged.

Any published preview starts from `dd2aa09` plus only this sidebar patch. Earlier
unfinished Vim/research changes must not enter it. The complete broad native
suite was not rerun for this visual pass; its earlier history-paging failure is
not reclassified as passing by focused sidebar acceptance.
