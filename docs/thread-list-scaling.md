# Thread list scaling

## First increment: bounded initial rendering

- Mount 50 project headers initially, with an explicit Show more action.
- Mount 50 threads per expanded project or state group initially.
- Do not mount collapsed project contents. Collapsing resets its loaded thread page.
- Include the selected project/thread outside the loaded page without mounting all predecessors.
- Reset pagination on filter/search changes; retain it across snapshot refreshes.
- Keep search, counts, pins, Later and mark-read actions based on the full snapshot.
- Cache inventory-derived filters, counts and sorts between clock ticks. Only Recent needs time-dependent filtering.
- Do not measure thread-list animation positions on unchanged clock renders.

The page size lives in `src/components/paged-list.tsx`. These are client-side rendering pages, not server-side data pages. Repeated Show more actions can still mount large lists. Collapse exit motion no longer retains hidden rows.

## Next increment: separate live state from inventory browsing

1. Maintain a server-side thread metadata index, updated by upstream session events with periodic reconciliation. Avoid per-thread hydration of unchanged historical sessions.
2. Expose paginated project summaries and thread queries, with server-side search and deterministic cursor ordering. Bind cursors to their query/order and define how live changes invalidate them.
3. Keep live working/attention state and global counts independent of loaded historical pages. Fetch selected/deep-linked threads by ID.
4. Migrate snapshot consumers together: chat navigation, finder, unread receipts, pins, Later, catch-up and session actions currently assume an inventory-wide snapshot. Missing from a page must never mean deleted.
5. Define global/project mark-read semantics against the full matching inventory, not the browser cache. Read receipts currently live in browser storage, so server summaries/search need an explicit receipt overlay or synchronized receipt store.
6. Replace full-inventory snapshot broadcasts with bounded live updates plus query invalidation; keep reconnect reconciliation.
7. Virtualize project headers and thread rows so repeated browsing also has bounded DOM cost. Preserve keyboard focus, selection and scroll anchoring.

## Validation

Current regression tests cover a 100,000-item paging input, project/state pagination, unmounted collapsed rows, full-inventory unread actions, search beyond mounted rows, selected-item inclusion and pagination reset/retention.

Before claiming end-to-end scale support, benchmark 100,000 threads across 1,000 projects, initial indexing, event bursts, query latency, snapshot/update bytes, memory, multiple windows and scroll responsiveness. The first increment does not bound upstream inventory requests or snapshot memory.
