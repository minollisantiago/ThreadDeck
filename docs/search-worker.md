# Persistent conversation search worker

Conversation search permanently uses **one persistent Node worker by default**.
It runs in the WSL backend, not Windows Electron. Proposals, uploads, the monitor
and other databases are unchanged. No Rust, migration, second search index or
search-ranking change is required.

## What moved

```text
React history-search dialog
          |
GET /api/search (same loopback/same-origin protections)
          |
Async backend interface — bounded pending work, request cancellation
          |
Persistent worker
  ├─ Existing search.sqlite connection + SQLite FTS5 queries
  ├─ Fuzzy title/project ranking and bounded results
  └─ History synchronization, metadata checks, replacement and pruning
```

The existing `search.sqlite` path and schema are retained, including
`THREADDECK_DATA_DIR`. Cached history remains searchable during upstream outages;
the existing indexing/error fields still reach the dialog. Full-history fetches,
unchanged-session skipping and successful-sweep-only pruning are preserved.

Indexing yields between atomic conversation replacements; pruning commits at
most 16 removed conversations per transaction and yields between batches. A
single expensive search or conversation replacement is not interruptible midway.

## Startup and emergency rollback

The change takes effect when a **new ThreadDeck backend starts**. Reopening only
the desktop may reuse the already-running backend and therefore not load it.
Backend startup logs show `Conversation search mode: worker` or `inline`.

When launching a backend yourself from WSL, with an already-built app:

```sh
# Normal production startup (worker is the default):
npm start

# Explicit worker selection:
THREADDECK_SEARCH_MODE=worker npm start

# Emergency rollback / controlled comparison on a later backend launch:
THREADDECK_SEARCH_MODE=inline npm start
```

Stop the previous backend before switching modes; do not run both against the
same index at once. If its launcher owns other services, use the established
launcher/service ownership procedure rather than killing arbitrary processes.
**No Kimaki bot/fork update or bot restart is needed for this feature.** No running
services need to be restarted beyond the ThreadDeck backend to load this change.

### Manual checklist

1. Open the normal app. Use **Ctrl+K → Search conversation history**.
2. Search a known old phrase, a title with fuzzy spelling, a word prefix, Unicode
   text, an empty query and a missing term. Verify ordering and excerpts match
   inline mode; search must include cached threads outside the visible sidebar.
3. Type quickly, change queries, close/reopen the dialog and repeat in detached
   windows. Abandoned requests should not build an unlimited worker queue.
4. While the index is refreshing, navigate threads, use the composer and receive
   ordinary chat updates. Assess responsiveness, not just search duration.
5. Create/change a conversation through normal use; allow the minute refresh and
   verify its text appears. Verify cached results remain during a naturally
   occurring service outage; do not stop your bot merely to test this.
6. Close/relaunch through the usual owner, verify cached results and clean exit.
   Compare worker/inline under similar data and workload. Record memory too:
   the prototype showed extra worker memory rather than a memory reduction.

Windows+WSL manual interaction and real-corpus tail latency remain user validation;
the automated app smoke uses built React/Chromium and isolated loopback fixtures.

## Limits and failure behavior

- At most **32 pending searches**, including the active slot, across all windows.
  Excess work returns the existing sanitized HTTP 503 search-unavailable response.
- Only one search is posted to the worker at a time. Cancelling an active request
  drops its result but retains the occupied slot until completion; a cancelled
  queued query is removed. Browser disconnects trigger cancellation.
- Worker readiness has a **10-second** deadline. Each search has a **15-second**
  deadline including queue time. An active query that exceeds its deadline fails
  the worker and pending searches rather than wedging the queue indefinitely.
- Errors/unexpected exits fail pending searches without taking down other backend
  routes. There is **no silent inline fallback or automatic worker restart**.
  Logs report the failure; start a new backend to recover the search worker.
- Shutdown rejects outstanding reads, aborts upstream indexing requests, closes
  SQLite cooperatively and waits for worker exit. After **5 seconds**, it requests
  forced termination. Existing SQLite transactions protect replacement atomicity;
  no search writes are replayed automatically.
- This is still one search worker: expensive operations can delay other searches.
  It protects unrelated HTTP work; it does not guarantee faster search or reduce
  existing full-inventory/network costs elsewhere in the application.

## Automated verification

```sh
npx vitest run server/search.test.ts server/search-worker.test.ts \
  server/search-worker.integration.test.ts server/http.test.ts
npm run test:search:app
```

The app smoke traverses the actual built UI → production HTTP handler → real
worker against scratch cached history. It does not mock `/api/search`, invoke
Kimaki or touch the live index. Worker integration tests cover loader startup,
cached results/reopen, offline sync health and explicit inline rollback. Lifecycle
tests cover queue limits, cancellation, deadlines, crashes and shutdown.

Initial implementation verification: backend/history-search regression tests,
production build/typecheck and the real-app smoke passed. The full regression
suite retained seven existing failures in
`src/chat/html-preview.test.tsx` and `src/chat/session-finder.test.tsx`; those UI
files and failures are outside this search-worker change.

The motivating synthetic A/B experiment kept the search implementation unchanged.
At 50,000 sessions under mixed search/indexing load, unrelated HTTP p95 fell from
approximately 177ms to 1.4ms, while search p95 increased from 235ms to 248ms and
sampled peak process memory increased by about 68MiB. These fixture results
justify isolation, not a promise of faster searches or lower memory in every
workload. The prototype and generated reports are not production dependencies.

Decision and experiment discussion:
https://discord.com/channels/1526236793048141935/1580197953057062934
