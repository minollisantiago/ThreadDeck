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

This dependency fix is **not** native rendered-HTML parity. The Rust attachment
viewer still exposes inert source until an actual rendering isolation boundary
is implemented and verified. Do not put attachment scripts into Rune's process,
a privileged Electron origin, or the backend origin.

Verification: nine Electron HTML-preview tests, 47 desktop integration tests and
the TypeScript/Vite production build pass. The full JS run has 630 passing tests
and five unrelated failures: the packaged ffmpeg binary is absent after the
intentional `npm ci --ignore-scripts`, and four session-finder assertions expect
older UI labels. These are not claimed green or weakened by this patch. The
remaining audit advisory is the separate transitive `ws` dependency
([GHSA-37g9-w4hg-h9qr](https://github.com/advisories/GHSA-37g9-w4hg-h9qr));
DOMPurify no longer appears in the audit report.
