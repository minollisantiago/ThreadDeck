# Automatic conversation cleanup

ThreadDeck automatically hides eligible conversations after **30 elapsed days**.
**Deletion is off by default**. Under Threads → Manage conversations (archive
icon) or Rune → Manage, open Retention settings. Select one project and type
DELETE to enable automatic removal after **60 days of inactivity**. This is
60 total, not 30 + 60. Both limits are configurable positive whole days;
deletion must come later. Hiding applies to all projects. Only one project
at a time can have automatic deletion enabled. Saving the policy restarts a
24-hour minimum grace period; removal also requires at least 24 hours hidden.

## What counts as untouched

The inactivity clock is the latest verified OpenCode session update or execution
idle timestamp across the owner and its recursive descendants, including children
with separate linked threads, plus the latest known completed response for the
conversation. Prompt admission, execution, renames and other upstream session
mutations can refresh that clock. Listing, opening, marking read and upstream
view acknowledgments **do not** refresh it. The cutoff is strict: exactly N days
old is not yet eligible. Unknown, invalid or future activity cannot qualify.

Pinned, Later, unread, explicitly kept and proposal-linked conversations are exempt. Running agents, queued OpenCode inbox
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
30-per-project window. Filter Hidden / All, project and title. Hidden conversations also remain
in the existing title finder and full-history search. Direct and detached-window
navigation still use the complete snapshot.

**Restore** immediately returns a conversation to normal list eligibility and
starts a new policy interval without changing its upstream activity timestamps.
**Open** in management restores a hidden conversation before opening it. Pin or
mark Later to exempt it indefinitely. Sidebar filters, collapse state and the
normal per-project row limit still apply. Disabling cleanup stops new hides;
existing hidden conversations remain available to restore.

The updated server shares the policy, hidden markers, Keep flags and restore
grace across both clients. Main windows report local protection IDs and lease
open threads. A profile must sync before the server knows about its protections;
offline changes are not visible. Previously reported protections persist. Use
Keep for durable shared exemptions. An older backend uses the original
browser-local hide-only behavior. Update the server and prepared Kimaki bridge
together. Automatic removal runs on main client sync, at most one root a minute.

## Explicit deletion and recovery

To clean a project manually, hide eligible conversations first, choose Hidden,
select a project and individual rows or all eligible matches, then review the
frozen selection. Type DELETE to confirm. Manual removal bypasses age limits.
The backend verifies linked roots and their actual recursive children, rejects
separately linked descendants, and rechecks activity after export. Each preview
expires after five minutes. A batch stops on error; completed removals stand.
External writers can still race the last check; OpenCode 2.0.29 has no conditional
delete. Failure of automatic removal puts that conversation on Keep for review.

Exports & recovery lists private, unsanitized transcripts under
`THREADDECK_DATA_DIR/session-exports` (normally `~/.local/share/threaddeck/session-exports`).
The server retains them indefinitely. They may include credentials or attachments.
Each removal requires a read-back checksum and saves one family export. Recovery
imports parents first and refuses conflicting IDs; partial imports require manual
review. Undo is not guaranteed: OpenCode does not export full events, unsettled
work, snapshots or external files, and Kimaki may need relinking. Discord history
is separate. Search reconciles on the next successful sweep. Hiding does not
free space; deleting may not shrink SQLite and local exports need additional space.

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
