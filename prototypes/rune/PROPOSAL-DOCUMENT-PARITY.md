# Selected proposal document parity

Scope: selected proposal content from production `src/proposals/pane.tsx` and
`proposals.css`. The already matched proposal sidebar, Calendar, discovery empty
state illustration/scan workflow, and launch/decision dialog redesign are outside
this pass. Existing native review dialogs and stricter delivery safeguards stay.

## Reference measurements

Production Electron renderer and native Windows captures use identical synthetic
proposals at 1440×940, 1× scale, in charcoal dark and original light themes.

| Element | Measured Electron value |
| --- | --- |
| Header | 90px high, 24px horizontal inset, project badge and 14px title |
| Document | 48px horizontal / 32px vertical effective padding, 780px maximum page |
| Kicker | 14px icon, 9px type, reviewed date, status badge at right |
| Title | 27px/40.5px, weight 500, -0.9px tracking, 17px top / 10px bottom gap |
| Summary | 12px/22.8px, 25px bottom gap |
| Facts | 1.3 / 0.8 / 1 columns, 15px gap, 21px padding plus border, 8px labels |
| Section headings | 12px/18.6px weight 500, 12px following gap |
| Rationale | 12px/23.4px, preserved paragraphs |
| Evidence | 8px corners, 12px/16px padding, 15px file icon, 10px text, separators |
| Evidence caution | 15px trust icon, 10px/18px, 14px top / 27px bottom gap |
| Prompt | 11px/22px, 19px/21px padding plus border, 8px corners |
| Actions | 28px top gap, 22px top padding plus border, 36px controls, 12px gaps |
| Decision note | 10px label/input, separate optional hint, 37.5px input height |

State notes cover snoozed, dismissed and explicitly marked-done proposals.
Linked/outcome session cards appear before the submitted prompt. Pending delivery
appears below the prompt with reconciliation and explicit resolution review.

## Native safety and deliberate differences

- Evidence links preserve existing HTTP(S)-only validation: credentials, control
  characters, custom protocols, local file paths and scripts stay inert. No
  automatic browser opens, preview fetches or shell execution.
- Open session still requires fresh unique registered-project session/thread
  confirmation; no Electron-style fallback conversation is synthesized.
- Start session and all decision buttons open existing reviewed editors. They
  never dispatch directly from the document. The optional inline decision note
  seeds the existing editor, where original revision and UTF-16 limits still apply.
- Local note editing stays enabled during background read/write gate changes, so
  periodic journal reads cannot steal typing focus. Mutation controls remain
  guarded and visibly dimmed when disabled.
- Refresh retains the current local note; changing/removing selection clears it.
  Selection changes reset document scroll and collapse technical details.
- Existing operation journals, retained payloads, uncertainty warnings, checked
  backend resolution and no-automatic-resend contracts remain intact.
- IDs, revision, original launch timestamps, receipt metadata and linked IDs move
  to Technical details, rather than crowding the normal evidence reading flow.
- Unregistered-project evidence remains visible/read-only; the native header
  keeps its Return to conversation control. Empty/discovery artwork and scan
  controls are not newly implemented by this selected-content pass.
- Rune/Chromium font rasterization and locale/date formatting still differ. This
  is not a pixel-identical or full-client acceptance claim.

## Verification

- Workspace tests: document geometry, light/dark rendering, exact pending prompt,
  visibly disabled guarded launch, editable local draft, refresh retention and
  safe evidence URL rules inherited from the existing proposal tests.
- `scripts/verify-proposal-document.mjs`: 24 isolated native Windows D3D12 hardware
  scenarios, covering light/dark, scrolled actions, Unicode decision-note review,
  launch/dismiss/snooze/done/return reviews, all selected statuses, details,
  scroll reset, fresh linked-session rejection, unknown-delivery blocked launch,
  long title/reference wrapping, unregistered project, initial/cached errors,
  empty state, hidden sidebar and 125% scaling. Every backend mutation is refused
  and recorded; acceptance requires zero decisions, launches, uploads or writes.
- Proposal sidebar and schedules native suites remain regression checks.
- Preview builds use committed source plus only this scoped patch, excluding
  predecessor Vim/research work. Broad client acceptance, including the older
  history-paging regression, is not reclassified as passing by focused tests.
