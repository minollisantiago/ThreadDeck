# Search keyboard ergonomics

The Rust client now follows production Electron's workspace/session-finder and
conversation-search shortcut flow (`src/chat/workspace.tsx`,
`src/components/conversation-search.tsx`, `keyboard-shortcuts.tsx`).

| Shortcut | Behavior |
| --- | --- |
| Ctrl / Command K | Open the fuzzy session-title/project finder |
| Ctrl / Command K again | Toggle to published-message history search |
| Ctrl / Command K again | Toggle back to session titles; this is not a timed chord |
| Ctrl Tab | Open/return to the desktop session finder |
| Space, Space within 350ms | Open the session finder from an unfocused app background |
| Ctrl / Command Shift K | Retained native alias: open published history directly |
| Up / Down, Enter, Escape | Select, open, or leave search |

As in Electron's separate search components, switching title/history scope by
shortcut resets the query and selection. Scope buttons retain the existing native
query-preserving behavior. Title search uses local fuzzy ranking; history search
uses the existing backend published-content index, not an invented local corpus.
History debounce now matches the source's 70ms.

The approved full-document native search layout is preserved. No new modal,
sidebar replacement or sidebar visibility change is introduced. Existing slash
navigation remains unchanged by this keyboard pass.

Preview-phase key routing reaches Ctrl K/Tab before text editors and expanded Vim
handling, while Rune's IME and active-modal boundaries retain ownership. Repeats
do not cycle scopes. Spaces in text fields and Space activation on focused controls
are never intercepted. Other keys or pointer presses clear the background chord.
Escape restores the original focused control when available, and selecting a
result still focuses its conversation. Pointer hover selects the corresponding
result, matching the source finder. The native shortcut reference and search
footer describe the new flow.

Existing draft preservation, hidden-composer submission gate, history-result
identity checks, stale-result invalidation and receipt-driven navigation remain.
Scoped native tests exercise repeated Ctrl K, direct desktop/history shortcuts,
background vs typed spaces, cross-section access, modal ownership and unchanged
drafts/no outgoing prompts. Windows physical-keyboard/IME and visual acceptance
remain manual review.
