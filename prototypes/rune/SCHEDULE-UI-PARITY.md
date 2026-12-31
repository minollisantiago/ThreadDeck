# Schedules sidebar and selected schedule

Scope: production `src/schedules/sidebar.tsx`, `sidebar-row.tsx`, `pane.tsx`,
`schedules.css`, shared sidebar controls and lifted light-card tokens. Calendar,
proposal evidence, and schedule form redesign are outside this pass.

## Measured reference

Both renderers use the same five synthetic schedules in two projects at 1440×940,
1× scale: planned recurring and one-time, dispatching, failed, Unicode saved
instructions, timezone, thread destination and existing pre-run shell command.

| Surface | Electron values used |
| --- | --- |
| Sidebar | 430px, 14px radius, 17px effective horizontal inset |
| Heading | 20px/25px, weight 600, -1.3px tracking |
| Summary | planned/errors inventory totals, refresh and plus 30px controls |
| Search | 396×40px, 13px type, search icon, slash hint and clear |
| Filters | All / Recurring / One-time, 40px row, 12px type, 2px underline |
| Project heading | chevron/hash, 14px/21.7px weight 600, count pill, project plus |
| Schedule row | 61px, 12px/19.8px title, 9px local time, kind/error and run controls |
| Document header | 90px high, 24px horizontal inset, project and 14px title |
| Document | centered 800px maximum, 48px horizontal and 32px top effective inset |
| Title | 26px/40.3px, weight 500, -1px tracking |
| Next-run card | 10px radius, 24px effective inset, 17px planned timestamp |
| Instruction | 12px/24px, preserved newlines, 21px top / 29px bottom inset |
| Configuration | 170px label column, 17px row gap, 10px labels / 11px values |
| Actions | 36px controls, 10px gaps, separate safety explanation |

Dark project groups are borderless. Light groups, count pills, row selection and
markers use the same shared lifted-card tokens as the proposal sidebar. Extracting
those existing tokens to `appearance.rs` does not change proposal paint.

## Behavior and safety

- Search, kind filters, collapse, selection and refresh are read-only browsing.
- Project plus opens the existing editor for that exact registered project.
- Row Run now opens existing review, including the pre-run command warning;
  it never dispatches directly. Delete and edit retain existing guarded flows.
- Right-click Rename opens the existing revision-guarded editor focused on Name;
  this is not a new standalone rename dialog. A changed menu revision is rejected.
- Selection resets document scroll; technical metadata is in an explicit disclosure.
- Full instructions, destination, pre-run, overlap and error information remain
  visible. Failed/dispatching labels do not imply future execution or AI completion.
- Hidden sidebars are not duplicated inside the selected schedule. The rail's
  existing sidebar toggle restores browsing.
- Receipt-driven navigation, uncertain-operation lockouts, durable payloads and
  no automatic mutation retries remain unchanged.

## Verification and boundaries

- Workspace tests include source geometry, light row selection, full saved text,
  no embedded duplicate sidebar, timezone/invalid-time/failure formatting.
- `scripts/verify-schedule-ui.mjs`: 21 isolated Windows D3D12 hardware scenarios:
  dark/light, kind filters, search/clear, collapse, three alternate selections,
  pre-run review, project creation, scrolled actions, delete review, edit,
  technical disclosure, initial/cached errors, empty state, hidden sidebar, 125%.
  Every backend mutation is refused and recorded; passing requires zero mutations.
  `THREADDECK_SCHEDULE_VERIFY_EXE` selects an isolated scoped build.
- Compare production Electron renderer and native captures using identical fixtures.
  Rune/Chromium font rasterization, local date punctuation and clock stroke remain
  different; this is not a pixel-identical or full-client parity claim.
- Unregistered schedules remain explicitly visible rather than silently hidden;
  this preserves the prior native inventory behavior. Summary totals follow the
  registered-project reference inventory.
- This focused pass does not resolve or rerun the older broad history-paging
  regression. Published previews must exclude unfinished Vim and research files.
