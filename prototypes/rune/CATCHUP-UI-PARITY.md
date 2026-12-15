# Catch Up visual pass

Reference: production Electron `src/chat/catch-up.tsx`, `catch-up.css` and the
Catch Up tab markup in `workspace.tsx`. This pass changes Rust presentation only.

- Review summary tab now includes the 13px Newspaper and 12px close glyphs,
  source 10px button padding, selected ink and a shared underline spanning both
  buttons. Session tabs truncate within the source 55% pane limit.
- Review content keeps the 960px measure, 16px/500 heading, 28/46/40px scroll
  padding and ground background. At viewport widths <=900px it uses 24/22/40px.
- Group headings retain 15px/500 text, 10px count, hash, spacing and thread counts.
  Session articles retain 19px/22px padding and source separators.
- Session titles are actual keyboard/pointer links, not inert headings. Title
  and Open thread links underline on hover; Open thread uses the real 13px arrow.
- Heading/status spacing, 9px attention badges and source 10%-alpha attention
  background are matched. Below 500px titles/status stack with an 8px gap.
- You/Agent excerpts use source 12px/22.2px text and 10px author labels. The 52px
  prefix applies only to the first line, avoiding the previous whole-column indent.
- Loading, empty, cached/stale, connection and failed-preview states retain source
  wording/type. Retry uses the source refresh icon, 10px label and 5/9px padding.

No changes to pending/unread selection, project ordering, durable review-seen vs
read semantics, lazy bounded published-history fetching, retry ownership or
conversation/draft restoration. Viewing, retrying or opening a preview never
creates an agent prompt. Existing read-time policy still applies after entering
an actual conversation, not while looking at its summary.

Scoped workspace tests cover tab grouping, desktop/narrow measures, clickable
titles, read-state preservation and retry-only history queuing. Windows build
and manual visual acceptance are separate: source values are implemented, but
pixel-identical platform font rendering and screen-reader speech are not claimed.
