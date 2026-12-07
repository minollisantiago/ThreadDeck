# Detached thread windows

In Electron, use **Open thread in a separate window** in a conversation header
or a sidebar thread's right-click menu (also available with Shift+F10).
The new window contains the same transcript, session actions, composer, attachments,
model/command controls and preview UI as the main window's right-hand pane. There
is no sidebar, collapsed rail, resize divider or sidebar toggle. Browser-only use
does not offer the native window action.

## Architecture

```text
Conversation header → preload IPC (session ID only)
                            ↓
                 Electron main-process registry
                            ↓
             sandboxed BrowserWindow, shared Session
                            ↓
              /?thread-window=<encoded session ID>
                            ↓
              App → ChatWorkspace (thread-only mode)
                            ↓
                 existing ConversationPane
```

- The main process creates windows; no renderer-supplied URL, preload or window
  options are accepted. Repeat requests focus/restore the existing requested
  session window. Closing it allows reopening it.
- Each window has its own React root. Desktop live reads use Node networking in
  the main process: one dashboard event stream fans out to all windows, and
  conversation long polls use a restricted, cancellable IPC bridge. Neither
  consumes Chromium's six shared HTTP/1.1 connections, leaving those available
  for images, history, commands and submissions. Browser-only clients retain
  the existing HTTP/SSE path. There is still only one backend/service supervisor
  and one notification tray.
  This avoids React portals into another window, cross-document DOM ownership,
  and duplicating chat/composer implementations.
- IPC validates registered WebContents, its main frame and the dashboard origin.
  Window controls act on the sending window, not the application window. Each
  window receives external-link/navigation, webview and download safeguards.
- Microphone and clipboard permissions are installed once on the shared Electron
  Session and recognize all registered windows. Installing a handler per window
  would overwrite the previous handler and break the other windows' permissions.
- Appearance preferences and read receipts share same-origin localStorage;
  appearance changes propagate via storage events. The existing draft revision
  checks warn about simultaneous editing rather than silently overwriting drafts.
  Detached navigation does not overwrite the main workspace's last-session or
  sidebar preferences. Window titles track the selected thread.
- Tray suppression checks the focused visible window's thread, including detached
  windows. Closing a detached window leaves the main window/services running.
  Closing the main window closes detached windows and stops its services, except
  when the existing close-to-tray preference keeps the main window alive.

## Interaction choices

Opening a thread window creates an **additional view**, not a destructive move:
the main window remains usable, with its current thread and sidebar unchanged.
Existing finder/new-session shortcuts and session references remain available in
the detached workspace without adding a permanent sidebar. Reloading restores the
session encoded in that window's URL, independent of the main window's selection.
Unsaved drafts keep the existing cross-window conflict UI when edited in both.
Window geometry is not persisted separately for each thread.

## Validation

- `npm run test:desktop`: main-process ownership, IPC sender validation,
  deduplication, lifecycle, focused-thread tracking, shared Session permissions.
- `npx vitest run src/chat/desktop-navigation.test.tsx src/chat/session-actions.test.tsx`:
  exact-session startup, missing/delayed inventory, absent sidebar, native action
  and launch errors.
- `npm run test:desktop:thread-window`: builds and launches real Electron against
  an isolated fixture backend/user-data directory (no bot or live project).
  Verifies transcript/composer, no sidebar, theme sharing, reload, duplicate
  requests, submitting to the correct thread and closing only the detached window.
  The smoke test uses Chromium's headless Ozone backend on Linux.
- `npm run test:desktop:performance`: real Electron with four and eight windows,
  idle conversation polls held open, concurrent image/history requests, live
  message delivery and reload cleanup. Uses an isolated fixture backend and
  user-data directory, not the live bot. The native stream reconnects after
  failure and is closed when the last subscriber leaves; navigation/window
  destruction cancels that renderer's outstanding polls. Renderer IPC accepts
  only registered dashboard main frames and validated conversation/cursor IDs,
  never arbitrary URLs, methods, headers or mutations.
