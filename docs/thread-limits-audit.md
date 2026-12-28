# Thread limits: scope and necessity audit

> **Policy revised 2026-12-28:** the current sidebar uses a hard **30 All sessions per project**, **10 pins per project/channel** with a warning on excess attempts, and shows Later sessions in Active only during verified work. Legacy pins are preserved, but only each project's ten newest non-Later pins grant idle Active membership. The 50/60 requirements and validation below record the original December 8 audit, not the current limits. See [thread-list-scaling.md](thread-list-scaling.md) for current behavior.

Date: 2026-12-08. Status: **All window and selective cleanup applied in the working tree; bounded upstream inventory remains follow-up work**. The original inventory/ownership ledger below is retained as historical evidence, not a statement that removed modules still exist.

Origin: https://discord.com/channels/1526236793048141935/1579532638736351297

This document supersedes the unbounded-history browsing roadmap in `docs/thread-list-scaling.md`. It records what this thread introduced, including committed changes, and which parts still earn their complexity under the revised requirement.

## Implementation status after approval

- Implemented the per-project protected-first 50/60 selector and integrated it before project/state rendering. No pagination or selected-row exception remains; other filters and inventory-wide read/count semantics are preserved.
- Removed the new `ThreadIndex`, browsing routes/contracts, full-history backfill job/status/read locks and delta protocol modules/consumers/tests. Existing search persistence, native shared transport, memoization and collapsed-row unmounting remain. Runtime data and unrelated working-tree files were not removed.
- Kept targeted session/ancestor refresh, attention caching, event-queue/deletion fixes, native rename invalidation and cursor-order fixes. Added unarchive reconciliation coverage.
- Verified installed native descending pagination with a read-only 50-row probe: update timestamps were descending, creation IDs were not, and the continuation anchor's time equaled the last row's update timestamp. This is observed installed behavior, not a guaranteed contract across versions.
- **Remaining:** source startup/full repairs still walk every page and hydrate completion timestamps for all known idle conversations. Truncating these now would alter other filters, unread counts, saved-reference resolution, finder and restored/open conversation semantics. No new bounded source/reference API was shipped; existing identity lookup and targeted live refresh remain. This change bounds All row mounts, not full inventory memory/network/startup work.
- Validation after cleanup: production build/typecheck passed; 568 unit tests passed with the same seven pre-existing failures in HTML preview/session finder; 13 browser checks passed (eight cap cases plus existing unread/live-update checks). Desktop checks passed: 47 tests through `scripts/desktop.test.mjs`, four additional direct executions of its shared-transport suite, and two native responsiveness cases with four/eight windows. Image + snapshot probes took 6–24 ms, with one shared event stream. This is a small-window smoke measurement, not a 100k-inventory benchmark.

## 1. Current agreed requirement

- The **All** filter has a **50-thread budget per project**, not globally.
- Protected membership is **Later OR pinned**. Unread alone is not protected.
- Deduplicate a thread that is both Later and pinned.
- Protected threads consume the normal 50 slots first. Fill any remaining slots with the most recently updated unprotected threads.
- Only protected threads can extend the list beyond 50, up to a hard maximum of **60 per project**.
- If more than 60 protected threads exist, retain the newest 60 protected threads in this view; do not delete their flags or sessions.
- There is no Show more footer, page navigation, automatic continuation, or separate history browser in this requirement.
- The cap applies to All. Do not silently impose this cap on Active, Working, Attention, Recent, or Later.

Examples:

| Eligible threads in one project | All renders |
| --- | --- |
| 35 protected + 30 ordinary | 35 protected + 15 newest ordinary = 50 |
| 55 protected + 30 ordinary | 55 protected, no ordinary |
| 65 protected + 30 ordinary | Newest 60 protected, no ordinary |
| 60 unread, none Later/pinned | Newest 50, not 60 |
| 20 protected + 10 ordinary | All 30 |

Membership and presentation order are separate. `sessionOrder()` currently prioritizes working/unread status; sorting all rows through it and taking the first 50 would **not** implement the newest-unprotected rule. First choose membership by protected status and recency, then apply any retained display ordering. Use a stable ID tie-breaker.

Select per-project membership **before** state grouping, so switching from project grouping to state grouping cannot change the budget. An open/selected conversation must not silently become a 61st sidebar row; keep the conversation open independently of whether its sidebar row is in the window.

## 2. Provenance and footprint

The snapshot at the start of this audit contains:

- **One commit from this thread:** `9551066ecc1c3a62ec76b8b0037ad18f8f2ab785` — `Bound initial thread rendering with progressive pages`.
- That commit changed **13 files**, with 194 insertions and 34 deletions.
- This thread also has **41 pending files**, with 1,564 insertions and 127 deletions relative to the current HEAD at audit start. These include the requested standalone design study.
- Five files occur in both groups, so the total original footprint is **49 unique files**. This new audit document is additional and is not included in those counts.
- Current HEAD at audit start is `6ca37dd`, an **unrelated** desktop titlebar separator change. Do not revert it as part of this cleanup.

Ownership was checked against the commit's Discord attribution, the working diff, and this session's edit history. A path marked pending may be tracked with intent-to-add; it is not thereby committed.

These six pre-existing pending files are **not this thread's work** and must remain untouched:

- `electron/ThreadDeck-1ec7426de42209b7.ico`
- `electron/app-preview-loading-round-two.prototype.html`
- `electron/app-preview-loading.prototype.html`
- `electron/app-preview-port-history.prototype.html`
- `scripts/sidebar-shell-prototype.mjs`
- `src/sidebar-shell.prototype.html`

## 3. Necessity decisions

### Keep: small, independent improvements

1. **Do not mount collapsed rows.** Useful even with 50–60 rows per project. Preserve the existing controlled region and accessibility attributes.
2. **Memoize inventory-derived filters, counts, sorts, and Later/pinned/unread sets.** Avoid repeating them on every clock tick.
3. **Do not measure every row's animation geometry on unchanged clock renders.** Keep the motion dependency fix and its regression.
4. **Targeted event refresh and parent propagation.** Avoid re-fetching every idle historical session for a rename/status change. Keep event IDs, deletion handling, completion/ancestor correctness, and invalidations that arrive during a refresh.
5. **Project resolution maps and cached directory attention checks.** These reduce repeated work independently of pagination or a database.
6. **Targeted rename refresh and queued explicit refresh correctness.** These are useful correctness/performance fixes, not history-browser infrastructure.
7. **The upstream cursor/order fix and typed not-found handling.** Keep their focused tests. A continuation cursor should not repeat first-page ordering; a confirmed deletion is not a connection failure.

### Replace: committed progressive rendering

`PagedList` solves a different problem: it lets a user keep accumulating rows. It also applies to project headers and state groups, not only the All filter, and can append a selected item outside its page.

Replace it with one small, pure per-project selection function implementing section 1. Remove the pagination wrappers, scope-reset plumbing, footer CSS, and pagination-specific tests. Preserve memoization and collapse optimizations in the same files. Do **not** revert all of `9551066`; that would throw away useful work too.

There is no requirement to paginate the project catalog at 50 headers. Remove that behavior rather than interpreting the user's session limit as a project limit.

### Remove from the current delivery: persistent history index and browsing interface

The new `ThreadIndex` adds a second inventory database, raw-session mirroring, schema/permissions/repair/shutdown handling, cursor formats, catalog revisions, count queries, and three HTTP routes. None of the sidebar, finder, or navigation code currently calls these new routes.

It is not required to choose 50–60 All rows per project. The existing full-text search database predates this thread and must not be removed with the new `threads.sqlite` implementation. If a bounded loader needs direct lookup, prefer the existing upstream session lookup through a narrow adapter rather than retaining the whole new browsing interface for one method.

Recommendation: remove the new index implementation and its integration from the active change set, rather than continuing its client migration. **Do not delete any on-disk SQLite files as part of source cleanup.** They may already exist on a user's machine; removal of application code does not authorize data deletion.

### Simplify: completion hydration

Bounded concurrency, a deadline, and an unchanged-session response cache are useful. Hydrating **all historical responses** in background batches, persisting them, and globally disabling read actions until the entire inventory finishes is not required by the revised All window.

Keep bounded work for the sessions actually needed by the current view/live features. Remove full-history backfill scheduling, `responseBackfillPending`, and the app-wide notices/bulk-read gating if that historical job is removed. Retain the established unread/read-receipt semantics; do not silently change what project/global Mark read means because a sidebar row is hidden.

Do not remove the UI disclosure while leaving an incomplete full-inventory backfill running. Remove or change the job and its dependent UI/contracts together.

### Defer: new revisioned delta transport

The new snapshot/patch protocol is a real optimization, but not a prerequisite for this cap. It adds shared patch schemas/logic, per-connection revisions, gap recovery, Electron replay materialization, and Windows runtime packaging changes.

Recommendation: take these added protocol changes out of the minimal limit delivery and reconsider them only if bounded-window measurements justify them. Preserve the **pre-existing shared native Electron stream, cancellable conversation requests, HTTP fallback, and four/eight-window regression tests** from `3393598`. Removing the new delta protocol is not permission to remove that earlier connection-starvation fix.

The patch helper is also used by `ThreadIndex.save()`. Defer/remove those consumers together rather than deleting a shared file underneath a retained caller.

### Keep as evidence only: requested HTML study

`thread-pagination.prototype.html` was explicitly requested and delivered. Keep it as a clearly marked throwaway artifact of a rejected direction, not as a production dependency or an implementation plan. No one of its five browsing models has now been selected for production.

### Do not add yet: virtualization and a receipt-store migration

A 60-row per-project maximum removes the unbounded append behavior. Start with the cap and collapsed-row unmounting; profile aggregate expanded projects before adding virtualization. This is not a global DOM bound: many expanded projects can still produce many rows.

A new synchronized server-side receipt store and a whole-application snapshot-consumer migration are not prerequisites for a display cap. They become separate requirements only if we deliberately narrow the shared inventory contract, rather than simply limiting which All rows mount.

## 4. Complete file ledger

Legend: **C** = changed by committed `9551066`; **U** = pending changes from this thread. Decisions apply to this thread's hunks, not to the entire pre-existing file.

| File | Provenance | Decision |
| --- | --- | --- |
| `docs/thread-list-scaling.md` | C + U | Supersede the old roadmap; retain an implementation history pointer to this audit. |
| `e2e/fixtures.ts` | U | Keep the small query-string-safe event-stream interception; no product dependency. |
| `e2e/response-history-sync.spec.ts` | U | Remove from this delivery with the obsolete global backfill UI. |
| `electron/live-transport.cjs` | U | Defer added patch handling; preserve the pre-existing shared native transport. |
| `electron/snapshot-patch.mjs` | U | Defer the new delta-runtime shim with its protocol. |
| `scripts/desktop.mjs` | U | Remove only the new patch-module copy if deferring the delta protocol. |
| `scripts/live-transport.test.cjs` | U | Preserve baseline transport tests; defer new patch/replay assertions and query-format edits. |
| `scripts/multi-window-performance.test.mjs` | U | Preserve existing four/eight-window probes; defer added delta-specific fixture/assertions. |
| `server/http.test.ts` | U | Keep baseline security/SSE tests; remove/defer only new index/delta-specific checks. |
| `server/http.ts` | U | Remove new indexed browsing routes; defer delta framing/cache. Preserve existing HTTP/SSE protections and backpressure. |
| `server/index.ts` | U | Remove `ThreadIndex` construction/injection/closure. A duplicate-shutdown guard can remain independently. |
| `server/monitor.test.ts` | U | Split: keep targeted-refresh/deletion/ancestor/queue tests; replace full-history backfill and persistence expectations with bounded-window tests. |
| `server/monitor.ts` | U | Keep targeted live refresh and resolution/attention improvements; remove persistent-index coupling and full-history backfill. Bound source work as a separate verified step. |
| `server/sessions.test.ts` | U | Keep focused targeted-rename-refresh regression. |
| `server/sessions.ts` | U | Keep targeted rename reconciliation rather than a full inventory sweep. |
| `server/snapshot-patch.test.ts` | U | Defer with the new delta implementation, not as a standalone unused test. |
| `server/source-inventory.test.ts` | U | Keep cursor/order and typed-deletion regressions; revise expectations only when changing actual upstream inventory scope. |
| `server/source.ts` | U | Keep event identity, cursor fix, typed not-found and useful cancellation. Existing `recent()` still walks every page; that behavior was not introduced by this thread. |
| `server/thread-index.test.ts` | U | Remove from this delivery with the new persistent index. Its passing scale test is not a reason to keep an unnecessary module. |
| `server/thread-index.ts` | U | Remove the new persistent inventory/query module from this delivery. Do not delete runtime databases. |
| `server/thread-inventory-http.test.ts` | U | Remove with the unused inventory browsing routes. |
| `shared/live-snapshot.ts` | U | Defer new revisioned frame/patch schemas with the protocol. |
| `shared/model.ts` | U | Remove only the added `responseBackfillPending` field if removing that job. Preserve existing session/project/snapshot schemas. |
| `shared/snapshot-patch.d.mts` | U | Defer new patch declarations with their consumers. |
| `shared/snapshot-patch.mjs` | U | Defer patch computation/application together with delta transport and persistent-index consumers. |
| `shared/thread-inventory.ts` | U | Remove new cursor/page/query contracts with the unused indexed browsing routes. |
| `shared/update-timing.ts` | U | Review/simplify separate inventory-vs-live cadence. Five minutes is an implementation choice, not a user requirement; preserve existing live/staleness timing. |
| `src/App.test.tsx` | C + U | Keep collapse/read-state/selection regressions; replace pagination/global-backfill tests with All-only per-project 50/60 cases. |
| `src/App.tsx` | C + U | Keep memoization; replace project/thread pagination with capped All membership; remove full-history sync notice/props when removing its job. |
| `src/chat/catch-up.test.tsx` | U | Remove only added full-history-pending assertions if removing that contract. Preserve existing review-summary tests. |
| `src/chat/catch-up.tsx` | U | Remove only the added global history-pending copy/prop; preserve the review summary. |
| `src/chat/workspace.tsx` | U | Remove only backfill-prop forwarding. Preserve existing navigation/history/selection behavior. |
| `src/components/desktop-titlebar.tsx` | U | Defer added delta message typing only; preserve unrelated titlebar work and the existing desktop bridge. |
| `src/components/paged-list.test.tsx` | C | Replace tests of append paging and selected-item overflow with cap-membership tests. |
| `src/components/paged-list.tsx` | C | Remove/replace progressive loading; it permits unlimited growth and extra selected rows. |
| `src/components/project-collapse.tsx` | C | Keep unmounting hidden row content. |
| `src/components/project-unread-pill.tsx` | U | Remove only full-history `responseSyncing` disabled state if removing its job; preserve the established project-read action. |
| `src/components/state-panels.tsx` | C | Remove per-state paging. Render the same per-project-limited membership when All is grouped by state. |
| `src/components/thread-options.tsx` | U | Remove only obsolete global backfill gating; preserve grouping/collapse/read controls. |
| `src/components/thread-pagination.prototype.html` | U | Keep as requested throwaway design evidence; do not implement its browsing directions. |
| `src/hooks/use-later.ts` | C | Keep memoization and the existing saved Later state. Never delete saved keys as a result of the display cap. |
| `src/hooks/use-pinned.ts` | C | Keep memoization and the existing saved pins. Never delete saved keys as a result of the display cap. |
| `src/hooks/use-snapshot.test.tsx` | U | Preserve baseline stream/fallback/desktop checks; defer added revision/gap assertions with the protocol. |
| `src/hooks/use-snapshot.ts` | U | Defer added revision receiver/reconnect plumbing; retain pre-existing SSE, desktop subscription and HTTP fallback. |
| `src/hooks/use-thread-list-motion.test.tsx` | C | Keep the unchanged-render measurement regression. |
| `src/hooks/use-thread-list-motion.ts` | C | Keep dependency-controlled measurement; ensure future capped membership is represented in the order signature. |
| `src/hooks/use-unread.test.ts` | U | Remove only added full-history bulk-read gating tests with that job; keep read-state synchronization coverage. |
| `src/hooks/use-unread.ts` | C + U | Keep memoized unread calculation; remove the added global historical-sync guard if its job is removed. Unread does not grant overflow slots. |
| `src/styles.css` | C + U | Remove only `.paged-list-*` and obsolete `.response-history-status` styles. Preserve all other styling. |

## 5. Important limits on what we can simplify safely

**A render cap does not by itself bound upstream work.** The current `source.recent()` still collects every upstream page, and the separate full-text search indexer also has its own synchronization path. Hiding rows alone will not fix those costs. However, keeping an entire second database/history-browsing framework is not the only way to reduce them.

The installed `@opencode/client` session-list contract supports `limit`, `order`, `directory`, `project`, `parentID`, `search`, and `cursor`. The published V2 reference describes the default as newest 50. That is evidence that native bounded reads exist, **not** proof that one call returns the latest 50 linked ThreadDeck conversations by `time.updated` for a Kimaki project.

Before changing the source contract:

1. Verify what newest means in the installed server. The contract exposes asc/desc, not an explicit updated-at sort field. Sorting a truncated creation-order page locally cannot recover recently resumed old sessions outside that page.
2. Respect Kimaki project/channel membership and external worktrees. An exact directory filter is not equivalent to the current `projectFor()` association, and upstream project IDs are not Discord channel IDs.
3. Apply the count to rendered root conversations, not raw delegated-child session records. Native children roll up into their owner; independent forks can have their own threads.
4. Pins/Later are browser-local keys of the form project ID + thread ID. A server-side window cannot retain old protected threads unless it receives/resolves those saved references. A narrow reference-fetch path may be needed; unread state does **not** need to become the protection mechanism.
5. Existing navigation, detached windows, restore, global/project read actions and finder currently use the inventory snapshot. Do not truncate it indiscriminately and make an out-of-window conversation appear deleted. A view selector can be small even when those existing callers still need independent lookup.
6. A 50/60-row All window is not permission to shrink other filters, delete flags, change global counts, remove existing history search, or retain only 50 raw sessions globally.

Sources checked:

- Installed contract: `node_modules/@opencode/client/dist/promise/generated/types.d.ts` (`SessionListInput`).
- V2 client guide: https://opencode.ai/v2/docs/build/client
- V2 reference: https://opencode.ai/v2/docs/api
- Published contract: https://opencode.ai/v2/openapi.json (`GET /api/session`). The published contract can differ from the installed client/server; verify installed behavior before implementation.

## 6. Minimal follow-up plan

1. Selectively remove/defer obsolete features in section 3, preserving earlier user work and unrelated commits. Use a follow-up change for committed hunks; do not reset/revert the whole branch.
2. Implement one pure selection function for All using project sessions, Later IDs and pinned IDs. Keep the normal budget and overflow allowance explicit (50 + 10); no additional settings screen is required by the current request.
3. Integrate that selection for both project/state grouping without a continuation footer, a project-count page limit, or an automatic selected-row exception.
4. Test independent projects, 35+30, 55+30, over-60 protected, Later/pin overlap, unread-only rows, recency ties, snapshot refresh, other filters, and open conversations outside the All window.
5. Separately implement the smallest bounded source/reference lookup needed for the agreed view, after verifying the six constraints above. Keep unrelated finder/read-state behavior intact rather than starting a broad migration.
6. Measure real request counts, live update latency, row mounts and multi-window behavior. Revisit optional delta transport or virtualization only for a measured remaining problem.

The previous implementation's last full validation was 585 passing tests and seven known pre-existing failures in `src/chat/html-preview.test.tsx` and `src/chat/session-finder.test.tsx`, plus 48 desktop tests and six targeted browser checks passing. That validates behavior, not the necessity of the broader architecture. Tests were not rerun for this documentation-only audit.
