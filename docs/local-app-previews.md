# Local app previews: experimental implementation and mobile design

## 1. What is implemented

The desktop title bar's **monitor button** opens one separate **Local app preview**
window. Start the app's development server yourself (or ask the agent to start it),
enter `5173`, `localhost:3000`, or a complete loopback HTTP(S) URL, then **Connect**.
Paths, queries and fragments are supported. Connect again to switch targets;
**Reload** retries a stopped/restarted server or refreshes a static page.
**DevTools** opens the app's inspector, not the dashboard's inspector.

**390px viewport** constrains the content width; height follows the window. It does
not emulate touch, device pixel ratio, Safari, Android WebView, safe areas or an OS.
This is a working, deliberately small experimental feature, not a native emulator.
There is no browser-only fallback, automatic navigation/discovery, process launching,
file watcher or server lifecycle management. Closing the preview leaves the app
server running. Closing the main dashboard destroys the preview and its web contents.

The preview uses ThreadDeck's frameless title bar, bundled JetBrains Mono font,
button treatment and shared sidebar search-field CSS. Its colors follow the
dashboard's current appearance, background and accent, including live theme
changes. Before connecting (and on connection failure), a ThreadDeck icon and
instructions are centered in the available content area. The toolbar measures its
own height so wrapping controls never overlap the app view at smaller window sizes.

Focus the address bar to search **Recently connected** apps by page name, port or
address. Each suggestion shows the app's page title, a separate port badge and its
saved URL; missing titles fall back to hostname:port. ↑/↓ and Enter fill the bar
without navigating; Connect (or a second Enter) opens the selected app. **Forget
all** clears the history. The list reserves space above the native app view rather
than disappearing behind it.

The last 20 successful connections are saved locally in `app-preview-history.json`
inside Electron's user-data directory and survive desktop restarts. Failed attempts
are not added. Addresses retain their path but omit query strings and fragments
to avoid retaining URL tokens. Title changes update the saved app name. No
credentials, browser cookies or app storage are saved in this history; there is no
server availability check until the developer explicitly connects.

```text
Agent edits files → project's watcher/dev server → HMR WebSocket / live reload
                                                     ↓
ThreadDeck dashboard → validated IPC → preview BrowserWindow (trusted toolbar)
                                      └─ WebContentsView (local app, no bridge)
```

Vite HMR works without intercepting traffic: Chromium loads the original app URL,
and the dev server's client connects to its normal WebSocket. State preservation
depends on the framework and kind of edit; a full page reload normally loses
in-memory state. Static servers need Reload unless they already inject live reload.
ThreadDeck cannot turn an arbitrary server into a hot-reloading server.

### Architecture and trust boundary

The existing shell is a sandboxed Electron renderer with a narrow preload bridge;
it only navigates to the dashboard and hands external conversation links off to
Discord/the browser. The Windows runtime is copied from WSL by
`scripts/desktop.mjs`. Existing startup, tray and conversation windows stay separate.

`electron/app-preview.cjs` owns the new preview lifecycle. A local-file toolbar has
its own small preload; app content gets **no preload, Node integration or desktop
bridge**. A `WebContentsView` avoids the dashboard's iframe/CSP/frame-ancestor
restrictions without weakening them or enabling Electron's discouraged webview tag.
The runtime copy list includes the shared chrome stylesheet, preview assets and
the `preview-history.cjs` persistence module.

- Only loopback HTTP(S), no URL credentials, no dashboard port.
- Main-process IPC checks the sender, main frame and exact toolbar file URL.
  Opening the window requires an existing trusted dashboard frame.
- App top-level navigation/redirects stay on the explicitly selected origin;
  popups and external protocol handoffs are denied. Enter a new URL to switch.
- App session uses a separate, non-persistent partition, not dashboard cookies.
  Permissions and downloads are denied. Web security and certificate validation
  remain enabled; self-signed HTTPS needs a locally trusted certificate.
- This is **not network containment**: app scripts, frames and subresources can
  still make ordinary browser network requests. Preview only trusted local apps.
  OAuth popups/remote redirects, media permissions and downloads are intentionally
  unsupported in this iteration. No sandbox flags or CORS bypasses were added.

### Windows / WSL

The renderer is native Windows Electron; `localhost` is the Windows host, not an
arbitrary Linux container. Windows-to-WSL localhost forwarding must work for the
app's port, just as it does for ThreadDeck's backend. Start with the exact URL
reachable from a Windows browser. Container ports must be published; remote
agent hosts need an explicitly arranged local port forward. A dev server bound
only to IPv6 may need `[::1]`, rather than the bare-port default `127.0.0.1`.
The HMR endpoint must also be reachable from Windows. Do not expose a development
server publicly or disable its host checks just to make this feature work.

## 2. Mobile feasibility

| Target | Practical viewing path | Live update reality |
| --- | --- | --- |
| Responsive web/PWA | Implemented Chromium preview | Existing HMR/live-reload server; not Safari fidelity |
| Android native | Accelerated Android Emulator or physical device; initially its own native window | Build/install/relaunch baseline; Android Studio Live Edit for supported Compose changes |
| Android WebView | Real emulator/device required for native bridge and System WebView | Bundled assets need redeployment; debug-only dev-server loading would be a separate app change |
| React Native / Expo | Android device/emulator; iOS device or Mac simulator | Metro Fast Refresh for supported JS edits; native dependencies/config need rebuild |
| Flutter | Android device/emulator or Mac iOS simulator | Flutter tool supplies hot reload; native changes may require restart/rebuild |
| iOS native | Xcode Simulator on a compatible Mac, or signed physical-device build | SwiftUI previews / Xcode development workflow, not generic browser HMR |

### Existing Android app: puntos-pokemon

Read-only inspection of the local `puntos-pokemon` project found a Kotlin Android
app (`com.familia.puntos`, SDK 35/minimum 26), Room-backed domain logic and a
production HTML/CSS/JS UI packaged in `app/src/main/assets/web/`. The previous
Compose UI is only a test reference. `docs/WEBVIEW.md` defines the native bridge:
the screen waits for confirmed Kotlin/Room snapshots; it is not a standalone SPA.

The production APK deliberately has **no INTERNET permission**, a fixed
`WebViewAssetLoader` origin and `connect-src 'none'`. Serving its assets on a port
does **not** reproduce the native data bridge, permissions, import/export pickers,
or Android rendering. A design prototype/test transport can be viewed in ThreadDeck,
but must be labeled fixture data, not a running Android app. Do not relax the
release WebView security or silently inject a fake native bridge.

For this app, use two loops:

1. **Fast visual loop:** a project-owned preview server/test transport for the web
   assets. Add a watcher/live reload in that project if desired; this implementation
   does not modify that repo or invent its runtime. Browser validation is partial.
2. **Real app loop:** `./gradlew :app:assembleDebug`, install the debug APK on an
   explicitly selected device and launch `com.familia.puntos`. Coalesce edits, allow
   one build at a time, and leave Room/user data intact. Never uninstall or clear
   data automatically. Existing release installs may have a different signing key:
   use an isolated debug application ID or a clean test device rather than replacing
   personal data. HTML assets inside an APK are not patched by browser HMR.

The app's `VERIFICATION.md` records an unsuccessful unaccelerated Android 11
emulator attempt with system-server restarts. This ThreadDeck environment has no
`/dev/kvm` and no Android SDK environment variables; SDK tools could still exist
elsewhere, but no reliable device runtime has been established here. Do not repeat
slow software emulation and call it a working preview. Prefer the Windows-host
Android Emulator with hardware acceleration or a physical Android device.
Compose Live Edit is IDE-managed, has code-change/API limitations, and does not
hot-reload this app's production WebView assets.

For network-backed debug apps, emulator `localhost` means the emulator itself;
`10.0.2.2` reaches the emulator host, or use an explicitly selected device with
`adb -s SERIAL reverse tcp:PORT tcp:PORT`. Windows ADB/WSL ADB are distinct hosts;
choose one toolchain and verify that forwarding reaches the intended dev server.
Neither networking trick makes the existing offline APK load remote assets.

### iOS constraints

Apple's iOS Simulator is part of Xcode on **macOS**, not available as a local
Windows/Linux/WSL emulator. Electron's mobile-sized Chromium viewport is not a
substitute for Safari/WKWebView or UIKit. The inspected Android app has no iOS
target, so viewing it in an iOS simulator also requires an actual iOS implementation.

On a Mac with the relevant runtime installed, a future host adapter can discover
devices with `xcrun simctl list devices --json`, build a simulator `.app`, boot,
install and launch it. A simulator build is not a signed device `.ipa`. A physical
iPhone is another testing path but needs the corresponding project, development
signing/provisioning and tooling; JS refresh only applies to frameworks supporting it.
From Windows, a remote Mac plus a user-approved remote view/stream is feasible,
not a local simulator. It adds authentication, latency and build synchronization;
leave it as a later opt-in integration, not a hidden dependency or cloud upload.

## 3. Next iteration: native devices, not window embedding tricks

Start with separate emulator/scrcpy/Simulator windows beside ThreadDeck. Cross-OS
native window reparenting is brittle and not provided by WebContentsView. A true
in-app device display needs a media/input protocol, not a URL pointed at an APK.

```text
Project target configuration (explicit, user-approved)
  ├─ web: local URL → current isolated Electron view
  ├─ android: selected ADB host + serial → build/install/launch → native window
  │                                        └─ later: device video + bounded input
  └─ ios: Mac-only host adapter → simctl/build → Simulator
           └─ Windows: unavailable locally / explicit remote Mac adapter
```

Recommended milestones:

1. Try this web window with a real project; decide per-project URL memory versus
   one transient target, multiple previews, and additional viewport presets.
2. Add a read-only capability/device panel (host OS, SDK tools, acceleration,
   devices, unavailable reasons). Require serial selection; never adopt a random
   attached phone or start heavyweight emulators on app startup.
3. Add explicit **Build & deploy debug** with cancellation, logs, debouncing and
   ownership tracking. No arbitrary shell commands accepted from preview content.
4. Android mirroring: evaluate scrcpy as a separate native window first. For an
   embedded view, implement/reuse a licensed stream decoder and input transport;
   a CLI executable alone is not a browser player. Handle orientation, audio,
   device authorization, disconnects and cleanup. Do not present screenshot polling
   as low-latency interactive emulation.
5. Only after local native workflows work: authenticated Mac adapter and optional
   remote streaming, with explicit consent before transferring source/builds.

## 4. Validation and remaining checks

- `npm run test:preview`: loopback URL normalization and rejection cases.
- `npm run test:desktop`: includes those policy tests and existing desktop tests.
- `npm run test:preview:electron`: launches the real installed Electron and a
  temporary Vite server; verifies actual HMR after a file write with edited input
  state retained, no Node/desktop/toolbar bridge in app content, 390px bounds,
  rejected app-origin IPC, denied geolocation, blocked external navigation, invalid
  target feedback, stopped-server feedback, and asynchronous disposal of app web
  contents when the owning dashboard closes.
  It also checks the centered empty state, bundled font, live light/dark colors,
  search-field border styling, disabled initial controls and measured toolbar bounds.
  Requires a working graphical Electron environment; not part of headless `check`.
- `npm run build`: checks the title-bar integration and application build.

The real Electron smoke test was run successfully under Linux/WSLg, not the native
Windows runtime. Its initial disposal assertion raced Electron's asynchronous
`webContents.close()`; waiting for destruction fixes the test, without changing
production cleanup. Still manually check native Windows port forwarding/HMR,
keyboard focus, smallest window size, close-to-tray and main-window quit. No Android
  device/emulator or iOS simulator execution is claimed. No bot was restarted.

The full `npm test` run recorded **511 passing / 7 failing** tests: three attachment
HTML-preview expectations in `src/chat/html-preview.test.tsx` and four session-finder
shortcut expectations in `src/chat/session-finder.test.tsx`. Those modules/tests
were not edited for this feature; they are left for their owning work rather than
being changed to make this feature's report green. Desktop tests (36) and the real
Electron preview smoke passed. A subsequent styling validation passed all 40 desktop
tests and the expanded Electron smoke test. The build passed with dependency annotation and
large-chunk warnings.

## 5. Primary references

- [Electron WebContentsView](https://www.electronjs.org/docs/latest/api/web-contents-view)
- [Electron security recommendations](https://www.electronjs.org/docs/latest/tutorial/security)
- [Apple Xcode system requirements and simulator support](https://developer.apple.com/support/xcode/)
- [Android Compose Live Edit and limitations](https://developer.android.com/develop/ui/compose/tooling/iterative-development)
- [Android Emulator networking](https://developer.android.com/studio/run/emulator-networking)
- [scrcpy project and device mirroring](https://github.com/Genymobile/scrcpy)

Local context inspected without editing: `puntos-pokemon/app/build.gradle.kts`,
`puntos-pokemon/docs/WEBVIEW.md`, `puntos-pokemon/VERIFICATION.md` (December 4, 2026).
