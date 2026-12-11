# Native desktop parity

This work is separate from the continuation thread's project/thread management,
schedules, proposals, plugins, HTML, audio and Vim work. Electron stays intact.

## Standalone Windows startup

Implemented `--launch-services=<config.json>` using the existing
`scripts/services.mjs` supervisor, never the Electron launcher. Install a current
Rust build with `node prototypes/rune/install-shortcut.mjs --exe <name.exe>
--standalone`. Installation only writes Rust-owned configuration/shortcuts: it
does not start services. `THREADDECK_SERVICES_ROOT` can explicitly select the
existing backend checkout; otherwise the clone's primary worktree is used.

The native startup screen reports WSL/dashboard/Kimaki progress and errors,
offers an explicit Retry and the Rust-owned startup log. Readiness requires all
three supervisor phases and a bounded, successful dashboard snapshot probe.
One service owner is shared by all native windows. Its private heartbeat lease
keeps owned services alive; the existing supervisor reuses external services.
Shutdown releases only this lease and, after a grace period, its own WSL wrapper;
it never searches for/kills external processes or restarts an existing bot.

Verified: unit tests for quoting, invalid config/progress and owned lease cleanup;
Windows cross-build; native D3D12 malformed-config recovery screen. Real cold
WSL/service startup was deliberately not run against the user's active services.
The automatic supervisor path is Windows-only; ordinary backend-connection mode
continues to work without a startup config.

## Remaining scoped desktop work

- [ ] System tray, native alerts, sound/pause preferences and close-to-tray.
- [ ] Themed Windows titlebar through supported Rune custom-frame APIs.
- [ ] Window bounds/maximize persistence and Windows taskbar identity.
- [ ] Complete separate-thread-window parity; preserve existing native detach.
- [ ] Save for Later, manual per-thread/project read/unread and context actions.
- [ ] Upload storage usage and explicit safe cleanup.
- [ ] Shared live snapshot transport across native windows.

Every completed feature is tested and committed separately. OS behavior not
exercised on the available Windows host must remain explicitly unverified.
