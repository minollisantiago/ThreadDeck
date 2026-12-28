# Thread list scaling

> **Current sidebar policy — 2026-12-28.** All displays at most **30 threads per project**, without overflow. New pins are limited to **10 per project/channel**, with a warning dialog when a pin is refused. Threads saved for Later also appear in Active while live status confirms work is running. The historical implementation notes below are not instructions to continue adding pagination/history browsing. See [thread-limits-audit.md](thread-limits-audit.md) for the original ownership ledger, cleanup status and remaining source-work limits.

## Current implementation

- `src/lib/thread-window.ts` selects All membership per project before display ordering/state grouping. Later OR pinned fills the 30 slots first; remaining slots use newest ordinary threads. Protected membership cannot exceed 30 either; recency and stable session ID decide which protected threads appear.
- Pinning an eleventh session in the same project/channel is refused from both the pin button and context menu; other projects have independent budgets. The modal explains the limit and returns keyboard focus on dismissal. Unpinning still works at/above the limit. Saved pins not currently in the snapshot count against their own project, and pins synchronize through the existing browser preference mechanism.
- Legacy saved pin sets above ten in a project are preserved, not silently deleted. New pins in that project are blocked until fewer than ten remain; each project's newest ten non-Later pins can include otherwise-idle sessions in Active. Working, attention, unread and selected inclusion remains independent of that pin-only allowance.
- When work stops or status goes stale, a Later thread leaves Active even if pinned, unread, selected or awaiting attention. It stays saved in Later throughout.
- There is no Show more control, project catalog pagination, per-state quota or selected-row cap exception. Other filters, search matching, full counts/read scope and saved flags remain intact. Open conversations continue using the full snapshot rather than the mounted sidebar rows.
- Collapsed rows stay unmounted; memoized derivations and targeted backend refreshes remain. Lifecycle events reconcile identified sessions/ancestors; quiet live refreshes do not rescan or rehydrate unchanged idle sessions.
- Removed the new inventory database/browsing routes, historical backfill/read locks and revisioned patch protocol. Existing full-text search and shared native Electron transport remain.
- **Not end-to-end bounded:** startup/reconciliation still need the complete source inventory and initial completion checks for existing inventory-wide filters/counts/read actions. A per-project All render cap must not silently truncate these consumers. Native descending pagination was observed to follow update timestamps, but Kimaki mapping, saved-reference lookup and consumer separation remain prerequisites for safely narrowing this contract.

## Historical roadmap (not current behavior)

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

## Second increment: incremental upstream refresh and transport

- Keep a shared in-memory session metadata index in the monitor. Session lifecycle events carry their session ID; only changed/running/just-settled sessions and affected ancestors need individual hydration.
- Reconcile live state every 30 seconds, and repair the complete inventory every five minutes. Reconnects, explicit full refreshes and events without usable session identity still force a complete inventory repair.
- Cache directory attention checks between reconciliations, invalidating directories affected by live sessions/events. Resolve project membership through indexed channel IDs and cached directory matches rather than repeatedly sorting registrations for every row.
- Treat an upstream `SessionNotFoundError` as authoritative deletion, while transient errors retain the last snapshot as stale. Preserve event invalidations received during in-flight refreshes and retry after failures.
- Fix upstream inventory continuation requests: ordering belongs on the first request, not alongside a continuation cursor.
- Browser and desktop subscribe to `/api/events?format=delta`. The initial frame is `{ revision, snapshot }`; later `patch` frames contain changed project metadata/session rows, removed IDs and health metadata. The default `/api/events` remains compatible with legacy full-snapshot consumers.
- Patches must follow the connection's revision sequence. Reconnect/gap recovery starts from a full baseline. Slow consumers retain only the latest pending state and compute their next patch from the last queued revision.
- Electron keeps one materialized baseline for newly opened windows but forwards only patches to existing windows. The Windows launcher copies the shared ESM patch implementation alongside the native transport.

Initial connection/reconnect still transfers a full inventory. Grouping/diff computation and client inventory memory remain proportional to inventory size. The separate full-text search indexer also retains its existing historical synchronization path.

## Third increment: persistent index and bounded response backfill

- Store raw session metadata, checked completion timestamps (including checked-null results), normalized thread rows and project metadata in `threads.sqlite` under `THREADDECK_DATA_DIR` (default `~/.local/share/threaddeck`). Updates are transactional; only full authoritative raw inventories may prune unseen raw rows.
- Restore cached conversations immediately on restart, explicitly stale with attention unavailable. Reconcile upstream before treating status as live. Retain persisted legacy thread links across temporary linkage bridge failures.
- Reuse persisted completion checks for unchanged sessions. Each live refresh checks at most 64 pending responses, with four requests in flight and a shared 1.5-second deadline. Recently affected sessions/ancestors take priority over cold history.
- Backfill the rest in background batches without repeating inventory/status/attention calls. Failed checks back off; background completion progress does not extend the freshness of live status.
- Explicit full refreshes queued behind in-flight work are honored, not mistaken for the current background batch. Native rename actions refresh their specific session rather than walking every historical page again.
- Expose `responseBackfillPending` in snapshots and live patches. The sidebar and review summary disclose partial counts, and global/project bulk-read actions wait until completion history is known. Individual read actions remain available.
- Index write failures do not invalidate live agent status. Inventory endpoints return unavailable until the index is repaired; invalid cached payloads are ignored and rebuilt transactionally after a complete authoritative sweep.

### Inventory query API

All routes retain the existing loopback-only, same-origin, read-only/no-cache protections:

- `GET /api/threads`: bounded thread pages, matching total, continuation cursor, inventory revision and source health.
- `GET /api/thread-projects`: bounded project summaries and full matching thread/working/attention/unknown-response counts. All includes empty projects.
- `GET /api/threads/:id`: direct lookup for selections and deep links, independent of any loaded page.

Query parameters: `q` (literal case-normalized substring, max 200 characters), `projectId`, `state` (`all`, `working`, `attention`, `idle`), `limit` (1–100, default 50), and `cursor`. Duplicate/unknown parameters and malformed or mismatched cursors return 400; unpublished/unavailable indexes return 503.

Thread pages use descending immutable IDs and a first-page high-water mark. Cursors are bound to the search/project/state/entity, but page size may change. Newer insertions do not displace continuation pages; deleting an anchor does not break continuation. Matching totals remain live and `changedSinceCursor` signals intervening changes. Edits/moves can change which older rows match; restart browsing to obtain a fresh view. This is live keyset pagination, not a frozen historical snapshot.

Project pages use normalized name plus ID. Catalog changes invalidate their cursors with 409; thread activity alone does not. Client receipt overlays are not yet sent to this API, so it intentionally does not implement an unread filter/count.

The API is ready, but the existing sidebar/finder/navigation still consume the compatibility inventory snapshot. Switching those consumers together is the next increment; initial snapshots and client inventory memory are not bounded yet. A first-ever uncached startup still has to discover the upstream metadata inventory; the bounded deadline applies to completion hydration, not that discovery sweep.

## Next increment: separate live state from inventory browsing

1. Stream/batch first-ever upstream metadata discovery instead of waiting for every inventory page. Persistent warm-start metadata and bounded response hydration are already implemented.
2. Connect the sidebar/finder to the indexed pagination API, retaining global counts and defining scroll/ordering behavior for live invalidations. The server-side query/cursor contract is implemented above. Preserve the finder's fuzzy matching: the current inventory query implements the sidebar's literal substring search, not fuzzy ranking.
3. Keep live working/attention state and global counts independent of loaded historical pages. Fetch selected/deep-linked threads by ID.
4. Migrate snapshot consumers together: chat navigation, finder, unread receipts, pins, Later, catch-up and session actions currently assume an inventory-wide snapshot. Missing from a page must never mean deleted.
5. Define global/project mark-read semantics against the full matching inventory, not the browser cache. Read receipts currently live in browser storage, so server summaries/search need an explicit receipt overlay or synchronized receipt store.
6. Keep the incremental transport, but replace full-inventory initial baselines with bounded live state plus query invalidation after migrating inventory-dependent consumers.
7. Virtualize project headers and thread rows so repeated browsing also has bounded DOM cost. Preserve keyboard focus, selection and scroll anchoring.

## Validation

Current regression tests cover a 100,000-item paging input, project/state pagination, unmounted collapsed rows, full-inventory unread actions, search beyond mounted rows, selected-item inclusion and pagination reset/retention. Backend/transport tests cover targeted event refresh, quiet idle inventories, settled-child propagation, deletion, reconciliation cadence, events during an in-flight refresh, cursor compatibility, a single-row patch in a 10,000-thread inventory, revision gaps, backpressure and desktop baseline replay.

The native Electron performance smoke test also exercises live patches and materialized baseline replay with four and eight windows, while confirming one shared event stream and responsive image/history requests. This small multi-window fixture is not a substitute for the large-inventory benchmark below.

Persistent-index tests cover reopen, checked-null response reuse, rollback/repair, invalid payload recovery, cached stale startup, legacy links, literal search, direct lookup, cursor scope, deleted anchors, catalog conflicts, bounded hydration, background-only batches and an index containing 100,000 threads across 1,000 projects. API tests exercise limits, full counts, stale health, unavailable state and the same local-only protections.

Browser checks at 390px and 1280px verify that incomplete-history notices fit the layout, bulk reads stay disabled until counts are complete, and existing per-project read behavior is preserved.

Before claiming end-to-end scale support, benchmark 100,000 threads across 1,000 projects, initial indexing, event bursts, query latency, snapshot/update bytes, memory, multiple windows and scroll responsiveness. The first increment does not bound upstream inventory requests or snapshot memory.
