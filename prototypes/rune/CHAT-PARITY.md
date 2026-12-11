# Native chat parity

First-pass status. Checked items are implemented, not a claim of pixel-identical
rendering. Keep Electron intact and never add inert buttons for missing workflows.

## 1. Header

- [x] Project badge, truncated title, verified status and stale fallback.
- [x] Acknowledged copy link, Discord action, tooltips and keyboard focus.
- [ ] Exact locale/platform typography and narrow-window comparison.

## 2. Transcript layout

- [x] 800-point content measure, 32-point avatar rail and 16-point gap.
- [x] Group continuations by author ID without merging stable virtual rows.
- [x] Separate local operator prompts, queued labels and stripped bot wrapper.
- [x] Selected Discord profile only for local/matching authors; other initials.
- [x] Approved Hush silhouette, verified working label, timestamps and edits.
- [x] Hush eye/tilt motion: source 4.6-second keyframes, native transforms and
      Reduced Motion calm pose; no application-state animation loop.
- [ ] Exact locale-matched timestamp formatting.

## 3. Message content

- [x] Body/headings, strong text, inline code, lists, rules, tables and quotes.
- [x] Code/diff cards with copy controls and completed-response text copy.
- [x] Clipboard acknowledgement, failure feedback and stale-callback guards.
- [x] Selectable streaming text, wide-content scrolling and safe HTTP(S) links.
- [x] Known Discord conversation links navigate internally.
- [x] Published-Markdown copy includes nested text, separators and embed fields.
- [ ] Exact source syntax palette and quote silhouette/margins. Media URLs stay
      excluded from copy, matching the renderer's published-Markdown serializer.

## 4. Attachments and rich content

- [x] File cards, size, native preview and Open attachment action.
- [x] Lazy bounded inline image thumbnails, loading/failure/size-limit fallbacks.
- [x] Enlarged modal preview, Escape, focus restoration and decode error display.
- [x] Staged attachment chips with removal controls.
- [x] Discord embed cards, accent containers, separators and interaction fallback.
- [x] Cached embed imagery only from allowlisted Discord proxy hosts; no original
      website tracking images. Attachment-backed media is deduplicated.
- [x] Native Save dialog with cancellation, completion/error feedback and a
      50 MiB download cap. Never overwrites existing destinations; Open attachment
      remains available for larger files or browser-managed downloads.

## 5. Compact composer

- [x] Source-derived width, gutters, box, input type, toolbar and focus border.
- [x] Auto-growth (62–180 points), internal scrolling and activity indication.
- [x] Attachment, Send, explicit Queue and keyboard shortcuts.
- [x] Upload/limit feedback and outgoing prompts in transcript delivery states.
- [x] One-shot IDs, uncertain-delivery lock, journal and non-destructive restore.
- [x] Native outgoing Markdown rendering with selectable source-preserving text.

## 6. Conversation states and reading

- [x] Empty workspace, empty thread, loading skeleton and unavailable history.
- [x] Reconnect, stale warning and stale-history submission gate.
- [x] On-demand conversation find, paginated history and stable message reveal.
- [x] Floating Jump to latest and existing reading/tail-follow protection.
- [x] Whole-response unread divider and Resume reading for appended/edited
      published messages, with bounded saved checkpoints and read-time fallback.
- [x] Per-thread scroll restoration and measured prepend anchoring (message ID
      plus sub-row offset, not estimated cumulative row heights).
- [x] Bounded in-memory reading cache: eight threads, 5,000 rows/16 MiB per saved
      thread and 32 MiB total accounted content. Cache eviction falls back to latest.
- [x] Discord fallback action directly inside the history error banner.

## 7. Later functional parity

- [x] Capability-gated Stop with confirmation and backend acknowledgement.
- [x] Searchable model/thinking picker; journaled control submissions preserve drafts.
- [x] Searchable command/skill picker, typed invocation routing and model-control aliases.
- [x] Automatic inline slash-popup activation without taking composer focus;
      arrow selection, Tab/Enter completion and Escape dismissal. Explicit
      searchable picker remains available; selection never sends a prompt.
- [x] Expanded native editor and Back to chat / Ctrl P, P transitions, preserving
      the draft and measured conversation reading position.
- [x] Private persistent drafts, caret/selection, restored-file warnings and
      cross-window revision conflicts with explicit Reload / Keep controls.
- [x] Native drag/drop files and clipboard-image paste, bounded uploads and
      ordinary text-paste preservation.
- [ ] Audio recording/playback/prompt controls.
- [ ] Safe rendered HTML preview, pinning, detached windows and Vim mode.

## 8. Verification

- [x] Dark/light transcript captures from synthetic native D3D12 fixtures.
- [x] Actual renderer capture and computed styles with matching fixture messages
      (`scripts/capture-chat-reference.mjs`). JetBrains Mono verified via CDP.
- [x] Group identity, operator boundaries, clipboard guards and editor-growth tests.
- [x] Native regression coverage for sends/queues, journals, previews, stale states,
      search, profile, appearance and sidebar motion unit tests.
- [ ] Exact pixel parity across all hover/focus/loading/error/selection states.
- [ ] Real coding-conversation validation with a human (no real prompts sent by tests).

Current source/native differences: timestamp locale (24-hour native versus source
browser locale), minor header/vertical spacing, platform font rasterization,
native explicit Queue action, and the missing workflows/content marked above.
