# Automatic conversation cleanup

ThreadDeck **hides**, never deletes, conversations untouched for more than **30
elapsed 24-hour days** by default. Open **Manage conversations and automatic
cleanup** (the archive icon beside the thread filters) to change the positive
whole-number day threshold or disable future automatic hides. The sidebar also
shows a Manage / Restore shortcut when conversations are hidden.

## What counts as untouched

The inactivity clock is the latest verified OpenCode session update or execution
idle timestamp across the owner and its recursive descendants, including children
with separate linked threads, plus the latest known completed response for the
conversation. Prompt admission, execution, renames and other upstream session
mutations can refresh that clock. Listing, opening, marking read and upstream
view acknowledgments **do not** refresh it. The cutoff is strict: exactly N days
old is not yet eligible. Unknown, invalid or future activity cannot qualify.

Pinned and Later conversations are exempt. Running agents, queued OpenCode inbox
items, forms, permissions, agent choices, errors, pending/uncertain bridge submissions, local
drafts and unresolved local delivery guards protect conversations.
Scheduled sends targeting an existing thread also protect that conversation.
Work in descendants protects ancestors. Selected conversations remain visible. New work or a
new protection resurfaces a hidden conversation.

Cleanup requires a connected, fresh, complete snapshot, available attention data,
and supported pending-work checks. Missing ancestry, ambiguous owners, failed
checks and older bridges fail closed. Inbox verification is incremental: at most
32 historical sessions per monitor pass, with concurrency four. Until a family's
checks are complete and fresh, it cannot be newly hidden. Inbox events invalidate
cached evidence; normal inventory repair recovers missed updates. Consequently a
large installation may take several passes to hide all eligible conversations.

## Browse and restore

The management dialog browses **all linked conversations**, not just the sidebar's
30-per-project window. Filter Hidden / All, project and title; results are sorted
by last known activity and paged in groups of 50. Hidden conversations also remain
in the existing title finder and full-history search. Direct and detached-window
navigation still use the complete snapshot.

**Restore** immediately returns a conversation to normal list eligibility and
starts a new policy interval without changing its upstream activity timestamps.
**Open** in management restores a hidden conversation before opening it. Pin or
mark Later to exempt it indefinitely. Sidebar filters, collapse state and the
normal per-project row limit still apply. Disabling cleanup stops new hides;
existing hidden conversations remain available to restore.

Preferences, hidden markers and restore grace periods are local to the browser /
desktop profile, alongside the existing pins, Later and drafts. Same-profile
windows synchronize via storage events. Cleanup runs only while the main
ThreadDeck interface is open; it is not a headless server retention job. Local
storage failures pause hiding and are reported in management. This deliberately
avoids an unattended server job that cannot see browser-local protections.

No OpenCode or Discord archive state is changed. No session, child, transcript,
attachment, worktree, receipt or search entry is deleted. Hiding does **not**
reclaim history bytes or reduce upstream metadata inventory size.

## Implementation evidence

The older research recommended retaining history and separating visibility from
retention. The requested product default (automatic hide after 30 days) supersedes
its earlier opt-in / illustrative 90-day suggestions, not its safety boundaries:

- [Session-management findings](research/threaddeck-session-management.md)
- [Verified OpenCode 2.0.29 activity semantics](research/opencode-session-lifecycle-verification-2026-12-23.md)
- [Session-data management proposal](research/session-data-management-proposal.md)

The local bridge's read-only `pending-work` route reports nonterminal and unknown
operation receipts without expiring or changing them. An older deployed bridge
without that route pauses automatic hiding; no native archive API is assumed.
