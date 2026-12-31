# Calendar UI parity pass

Scope: production `src/plugins/calendar/view.tsx`, `summary.tsx`,
`summary-sections.tsx`, repository/details surfaces and `calendar.css`. This pass
matches the Calendar workspace, not the separate Plugins settings manager.

## Reference and measured values

Both renderers use identical synthetic retained evidence: two projects, seven
days, overlapping linked/unlinked activity, a zero-duration event, midnight
boundary, partial token coverage, unavailable Git day, branches and follow-ups.
Captures use 1440×940 at 1× in charcoal dark and original light themes.

| Surface | Measured Electron value |
| --- | --- |
| Toolbar | 52px high, 14px horizontal inset, 12px gaps |
| Calendar title | 13px/18.2px, weight 600 |
| Navigation | 30×32px chevrons, 145px range trigger, 28px This week control |
| Project filter | 171×28px; display filter only |
| Grid | 48px hours column; days at least 100px; 52px per hour |
| Day headings | 54px fixed header, 12px label, 10px activity, today accent |
| Blocks | 8px radius, 5px padding, 28-minute minimum visual target |
| Unlinked evidence | diagonal project-colour bands, not a failure signal |
| Summary | 430px outer panel; 22px/18px content padding plus outer border |
| Session total | 28px/43.4px weight 700, -1px tracking |
| Sections | 20px gap, 18px padding plus rule, 12px/18.6px weight 600 heading |
| Activity/token bars | 60px maximum bar; 5px column gaps; full-report data |
| Repository heatmap | 24px cells, 5px gaps; one green scale across projects |
| Settings | 420px right-aligned date/timezone popover; saved/evidence disclosure |
| Activity dialog | 680px maximum width, 14px corners, 22px content gutters |

The timeline fills the document instead of appearing inside a second scrolling
report page. Fixed day headings and separately scrollable hour/day areas retain
the existing range-scoped scroll state. Minimum block height never changes the
reported duration. Full text stays available through the accessible label,
native hover tooltip and activity details; overflowing grid captions are hidden.

The summary now uses compact project rows, vertical activity/token bars,
repository heatmap, token breakdown disclosure, delegated calls, branch evidence,
no-linked-commit sessions, narrative and follow-ups. Clicking the selected project
again clears the display filter. The toolbar offers the same project choice.
Hidden sidebars are not duplicated below the timeline.

## Retained evidence and safety

- Opening Calendar or changing ranges reads the cache and refreshes missing or
  stale reports (over two minutes for ranges ending today or later in the
  reporting timezone, over one day otherwise). There is no periodic collection.
- Refresh requests collection in one click, even for fresh reports. Cached events
  stay visible under a yellow status dot while collecting. An existing job is
  polled every 1.2 seconds while visible. Saved snapshots and status reads never
  collect. Lost acknowledgements retain their durable guard against resends.
- Calendar navigation is exposed after a first-party settings GET confirms it
  enabled/available. Listing does not load a plugin runtime or collect a report.
- Activity and repository dialogs are mounted at the workspace root
  so modal focus/backdrop covers both sidebar and document. Escape/close restores
  the original trigger. Modal details do not submit prompts or modify evidence.
- Open thread retains fresh, unique registered-inventory verification; no
  fallback conversation is invented. The original recorded Discord URL remains
  a separate explicit user action.
- Exact report identity/range/timezone validation, local-day clipping, DST
  offsets, durable collection guards and no automatic resend remain intact.
- Exact interval offsets and full session/event usage remain in Source details.
  Possible commits remain distinct from confirmed ones. Missing Git/token/line
  evidence is labelled unavailable, not silently converted to zero.
- Saved UUID/link navigation, reporting project directories and raw report JSON
  remain under Saved snapshots and report evidence in Calendar settings.

## Verification and remaining differences

- Workspace regression tests include measured toolbar/day/hour geometry,
  summary placement, unavailable-vs-zero heatmap evidence, hidden sidebar,
  exact report identity, DST, range-scoped scroll and guarded collection.
- `scripts/verify-calendar-ui.mjs`: isolated Windows D3D12 hardware scenarios:
  light/dark, project filtering/clearing, linked/unlinked details, source details,
  close/focus recovery, unavailable/available repository details, token/coverage
  disclosures, settings/invalid range/saved snapshot, week navigation, status
  reads with preserved scroll, errors/cached errors, collecting states, hidden
  sidebar and 125% scale. `--refresh-only` exercises stale and manual refresh,
  pending and ready colors, and updated events against synthetic jobs.
- Event cards open on hover or keyboard focus. Date fields support YYYY-MM-DD
  text entry and a native month grid. Arrow keys move the cursor, Enter selects,
  and Escape cancels. Only Show range applies the settings to the report.
- This is not pixel-identical or full-client acceptance. It does not resolve
  the older broad history-paging regression, Snap/DPI or screen-reader acceptance.
- Published previews use committed source plus only this Calendar patch,
  excluding unfinished predecessor Vim/research changes. Calendar changes remain
  separate from the approved selected-proposal commit.
