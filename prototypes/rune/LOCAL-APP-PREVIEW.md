# Local app preview

The rail's Monitor action now opens a dedicated **Rune window** with a real
embedded Windows WebView2 surface. Rune does not bundle a browser engine: its
`NativeView` hosts the app-owned browser HWND inside Rune's layout. Reference:
https://github.com/anomalyco/rune/blob/f9a9ae8529d7eea8ac55142365184d08aee92413/ELECTRON.md

The primary chat process still does not link the browser engine. A versioned
`threaddeck-app-preview` companion owns the Rune toolbar, browser, temporary
profile and window. Closing the parent closes its owned preview through the
stdin lifeline; reopening the rail action focuses an existing preview rather
than creating duplicates. Theme changes travel over a bounded typed native pipe,
never through app-page JavaScript.

## Electron UI reference

`electron/app-preview.html`, `app-preview.css`, `app-chrome.css`,
`app-preview-ui.js`, `app-preview.cjs`, and `preview-history.cjs`.

- Separate 1100×850 window with a 500×360 minimum and 38px themed titlebar.
- 16/20px toolbar padding, 40px address field, source search glyph and placeholder,
  36px Connect/Reload/DevTools buttons with 150ms source hover timing.
- Real 390px centered browser viewport toggle; no fake device frame or mobile UA.
- Recently connected combobox with filtered names/URLs/ports, selected accent,
  arrow navigation, Enter-to-fill, explicit Connect, Escape/Tab handling and
  Forget all. Only successful connections enter the bounded 20-item native history.
  Query strings/fragments are removed; control characters and long titles are
  sanitized. Atomic history writes never touch Electron's saved connections.
- Ctrl+L selects the address; F6 moves between the native toolbar and page.
  Tab and Shift+Tab cross the page boundaries. F12 or Ctrl+Shift+I opens
  detached DevTools. F5 or Ctrl+R in the toolbar uses the last connected target.
- Responsive Hush artwork, eyebrow and explanatory copy in the empty state.
- Connecting relay with native renderer-owned orbit, layer, arrow and dot tracks,
  matching source periods and delays; Reduced Motion uses calm static poses.
- Connected, invalid-target, blocked-navigation, missing-runtime, timeout and
  failed-load feedback. Theme changes do not overwrite an unfinished address.

## Browser policy and lifecycle

- Only explicitly supplied loopback HTTP(S) targets: a numeric port,
  `localhost`, `127.0.0.1`, or `[::1]`. No credentials or dashboard port.
- Connect never starts a server, shell command, agent, upload or backend action.
  HMR/live reload is supplied by the user's already-running development server.
- Main-frame navigation/redirects cannot leave the selected origin. Switching
  origins requires another explicit Connect. Popups, downloads and all permission
  requests (including microphone, camera and clipboard) are denied.
- No IPC handler, preload, host objects or web-message bridge is exposed to app
  pages. The trusted toolbar is native Rune UI, not another web document.
- The HTTP resource guard rejects the dashboard port and local-file/custom
  schemes. Normal web subresources and development-server WebSockets are allowed,
  as in Electron; this is not an offline/static-HTML renderer or network sandbox.
- Each preview window has its own temporary browser profile, never the dashboard
  profile. App cookies/storage survive Connect/Reload within that window; normal
  closure drops the browser before removing its temporary profile. Crash-time
  temporary-profile cleanup is not guaranteed.
- Browser failures and stale callbacks cannot connect a superseded target or
  write a successful history entry. Failed loads wait for explicit retry.
- DevTools targets the app browser, not the chat process or native toolbar.

## Verification and boundaries

Scoped workspace tests cover URL/configuration bounds, origin/resource policy,
history sanitization, stale/failure transitions, source toolbar geometry, recent
selection without connection, the 390px viewport and synthetic non-launch safety.
Windows compilation includes the real NativeView/Wry integration.

From WSL with the Windows build and installed `libunwind.dll`, run
`node prototypes/rune/scripts/verify-app-preview.mjs`. It opens the real companion
with isolated history and a disposable loopback Vite server. The check tracks
document identity across HMR and resizing, exercises keyboard focus, history,
server restart and explicit recovery, detached DevTools and navigation guards,
then closes the parent pipe and removes the fixture.

Mixed-DPI resizing, screen-reader handoff, visual comparison and switching between
chat and preview during real coding sessions remain manual acceptance. Browser
embedding is Windows-only; Rune's pinned native-view API has no Linux backend.
