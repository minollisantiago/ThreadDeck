# HTML preview dependency gate

DOMPurify is now locked to 3.5.1, above the 3.5.0 fix for
[GHSA-hrxw-jjj6-2g2j](https://github.com/advisories/GHSA-hrxw-jjj6-2g2j).
The regression test reparses the advisory's nested-form payload and verifies that
`SAFE_FOR_TEMPLATES` expressions cannot reassemble. It failed against the former
3.4.17 lock and passes with 3.5.1. This test checks the dependency guarantee;
ThreadDeck's current static preview does not compile templates or enable that
option, so the advisory is not evidence of an exploitable ThreadDeck origin.

Electron's existing opaque sandbox, static network-denying CSP, script removal,
trusted-interactive consent/revocation and 10 MiB download cap are preserved.
Existing tests that compared interactive output with unparsed raw HTML were
updated to the already-established `interactivePreview` normalization contract,
including its `about:srcdoc` base for fragment links; product behavior was not
changed to satisfy those stale assertions.

This dependency fix did **not** itself implement native rendered-HTML parity.
The subsequent native boundary is described below. Attachment scripts must never
run in Rune's process, a privileged Electron origin, or the backend origin.

Verification: nine Electron HTML-preview tests, 47 desktop integration tests and
the TypeScript/Vite production build pass. The full JS run has 630 passing tests
and five unrelated failures: the packaged ffmpeg binary is absent after the
intentional `npm ci --ignore-scripts`, and four session-finder assertions expect
older UI labels. These are not claimed green or weakened by this patch. The
remaining audit advisory is the separate transitive `ws` dependency
([GHSA-37g9-w4hg-h9qr](https://github.com/advisories/GHSA-37g9-w4hg-h9qr));
DOMPurify no longer appears in the audit report.

## Native Safe/Unsafe HTML modes

The Rust attachment viewer starts with inert, bounded source. Choosing Preview
opens the Electron-worded **Trust this HTML file?** dialog. Safe is focused;
Escape chooses Safe. Unsafe requires its explicit button, and authorizes only
this open attachment. Reopening or changing attachment discards the choice.
Enabling interactive mode from Safe asks again; switching back to Safe drops the
interactive companion and creates a new static one, never mutating a live browser
from interactive to static. Source/Back/attachment change close the owned browser.

Both modes run in a separate temporary-profile WebView2 process, with a CSP
sandbox and **no `allow-same-origin`**, app IPC/preload or native host objects.
WebView2 web messages/host-object access are disabled. Device permissions,
popups, downloads, forms, workers, child frames and external main-frame navigation
remain blocked. Interactive mode permits inline/evaluated/external scripts,
HTTP(S) subresources/fetches and same-document fragment navigation. Its native
window title and the parent footer identify scripts/network as enabled.

The URL resource filter rejects file/non-web schemes, obvious local hostnames,
private literal IPs, and the current dashboard port plus the default dashboard
port **on every host**, protecting those ports even through DNS aliases and
redirects. This is not a general network egress firewall: a public hostname can
resolve to a private address on other ports. Unsafe HTML can send information to
external sites; consent is a trust decision, not a claim that arbitrary scripts
are harmless. The bounded 10 MiB pipe has no backend credentials, file paths or
application capabilities. Mode-specific readiness acknowledgements prevent an
old static-only companion being reported as an interactive success.

Verification uses disposable Windows executables/profiles: static script/network
denial; interactive inline/event/external script execution and fetches; an opaque
origin; host-object rejection; dashboard/local/file/redirect denial; disabled
popups/forms/downloads; and closing the pipe to revoke the renderer. Public HTTP
responses are synthetic CDP fixtures, not live external traffic. Native UI checks
cover default Safe focus, Escape, both modes, Safe replacement, re-enable consent,
and unchanged drafts/no prompt delivery. Unit tests reject stale consent and
mode-like filenames.

## Embedded native presentation

The companion remains a separate process, but its undecorated child window is
hosted in the attachment document's Rune `NativeView`. The companion validates
the live parent HWND, owning process ID and `RuneNativeViewContainer` class before
creating its child. The main executable still does not load WebView2. Native
clipping, resizing and modal hiding remain owned by Rune.

Embedding has distinct versioned Safe/Interactive readiness acknowledgements;
older companions cannot silently launch a standalone window instead. Source,
Back, attachment changes and Safe replacement drop the owned renderer and native
slot. Only native controller Escape/Tab events travel back over bounded stdout;
page scripts have no message bridge. The input pipe carries only HTML, focus
commands and its shutdown lifeline.

`scripts/verify-embedded-html.mjs` launches a disposable **live Win32 window** and
uses its same-user inspection pipe plus a test-only CDP endpoint. Offscreen
`verify-chat.mjs --html-only` verifies consent/layout/state only: its `--snap`
runner has no native HWND and must not claim embedded renderer readiness.
