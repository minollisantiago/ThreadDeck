# Main-body search experiment

The user requested testing search in the document area before choosing whether
to retain it or switch to Electron's dialog presentation. This is deliberately
not an attempt to reproduce Electron's dialog layout.

- Sidebar search is now a launcher; project groups remain visible and unchanged.
- The main document area offers Threads and Published messages scopes, a wide
  query field, full result titles, project labels and readable message excerpts.
- Scope switching keeps the query. Arrow keys select results; Enter opens the
  conversation in the same document area. Matching published text uses the
  existing message-find/paging implementation, not a second transcript renderer.
- Close/Escape restores the previous view and composer focus. The covered view
  stays mounted, transparent, inert and hidden from accessibility, preserving its
  draft and scroll state rather than rebuilding it. Hidden chat cannot acquire
  automatic read receipts or consume composer shortcuts while search is active.
- Ctrl+Enter/Queue shortcuts are consumed by search, never forwarded to a hidden
  composer. Clicking a sidebar thread also leaves search normally.
- Navigation Back restores the query/results; Forward restores the conversation.
  Opening or restoring search does not expand a hidden sidebar. Detached windows
  use the same main-body surface without mounting a sidebar or another dialog.
- Empty/loading/error/indexing states remain visible. Search retry is read-only;
  the existing debounce, revision guards and backend search protocol are reused.
  At most 100 result cards are mounted.

## Verification

`cargo test --manifest-path prototypes/rune/Cargo.toml --workspace --locked`
includes new layout, draft-preservation, selection, hidden-sidebar and detached
search checks, as well as the existing sidebar motion/navigation tests.

`bash prototypes/rune/build-windows.sh`

`python3 prototypes/rune/scripts/verify-search-workspace.py` uses synthetic
loopback data, temporary Windows state and a separate hardware verification
executable. It covers dark/light title search, message excerpts and opening,
Back/Forward, exact persisted draft/focus recovery, blocked Ctrl+Enter, hidden
sidebar, empty/error and a 1120px viewport. All backend mutations are refused;
acceptance requires none. Tests never use the real backend or submit prompts.

Search changes are separate from the committed sidebar pass (`94ca6fe`). Any
published test build must start from that commit plus only this scoped search
patch, excluding earlier unfinished Vim/research changes. The complete broad
native regression has not been rerun; the earlier history-paging acceptance issue
is not reclassified as green by these focused checks.
