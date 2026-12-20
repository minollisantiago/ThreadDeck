# ThreadDeck Rust client roadmap

This is a native Rust rebuild of ThreadDeck, not a replacement for Kimaki/OpenCode.
Electron is the functional and visual reference. Stay on the isolated
`prototype/rune-client` branch until replacement is explicitly approved. Keep one
reviewable commit per feature; match Electron's behavior/feel before improving it.

Source, Cargo binary and existing state-directory names remain unchanged for
compatibility. User-facing branding is **ThreadDeck Rust**. Never discard existing
drafts/windows as part of a rename.

## Delivery backlog

- [x] Persistent private drafts with caret/selection and attachment metadata.
- [x] Cross-window revision conflicts, explicit reload/keep controls.
- [x] Drag/drop files and clipboard-image attachments.
- [x] Connection/recovery indicators and preserved drafts.
- [x] Confirmed Stop turn/clear queue with backend acknowledgement.
- [x] Model/thinking selectors with backend capability discovery.
- [x] Searchable command/skill picker and correctly typed submissions.
- [x] Permission/input-needed presentation; published interactions link to Discord
      where no native backend response action exists (no fake Approve/Deny controls).
- [x] Catch Up: grouped pending-review batch, latest user/agent excerpts, lazy
      cache/retry/stale state, separate tab and seen-vs-read semantics.
- [x] Pinned conversations persist and keep idle threads in Active.
- [x] Detached native chat windows with shared-draft conflict protection.
- [x] Window-local bounded thread/search back/forward navigation (buttons and
      Alt+Left/Right); search queries/modes restored, drafts never replayed.
- [x] Conversation find next/previous matches.
- [x] Unread divider and automatic whole-response re-entry for
      appended/edited published messages, bounded reading-cache checkpoints and
      persisted read-timestamp fallback. No read receipt from the divider itself.
- [x] Safe static HTML attachment preview with a separate opaque-sandboxed,
      network-denying Windows WebView2 companion; inert source remains available.
- [x] Per-attachment Safe/Unsafe HTML consent: Safe is initially focused and Escape
      chooses Safe. Unsafe explicitly enables scripts and external HTTP(S), without
      app/native privileges. Switching to Safe replaces the owned renderer; trust
      is not persisted or inherited by another attachment.
- [x] Explicit published-audio playback in a separate local-only Windows WebView2
      companion: lazy load, pause/seek/speed/volume, waveform and error fallback.
- [x] Explicit published-audio forwarding into a newly protected single-audio draft
      upload; separate Send/Queue, durable transcription intent and capability gates.
- [x] Explicit trusted microphone companion, pause/resume/finalization/preview,
      protected upload acknowledgement and retained failed-upload retry; separate Send/Queue.
- [x] Virtualized line-numbered text/file previews with acknowledged Copy preview.
- [ ] Complete optional expanded-composer Vim parity (mature-engine core editing
      and independent persisted toggle implemented; advanced command/search/macro
      and block-selection presentation remain).
- [ ] Full dark/light, narrow-window, focus/hover/error and motion comparisons.
- [ ] Human-validated real coding conversation before replacing Electron.

## Remaining Electron workspace audit

- [x] Source/endpoint inventory in `WORKSPACE-PARITY.md`, including explicit
      unsupported/native-platform gaps; not a workspace implementation claim.
- [x] Native backend-folder discovery and confirmed project registration;
      registration never sends a prompt, uncertain completion uses read-only checks.
- [x] Acknowledged conversation rename using real session IDs, title validation,
      explicit `/rename` confirmation and read-only checks for uncertain outcomes.
- [x] Finish project-scoped conversation creation with durable drafts and
      receipt-driven navigation (discovery/registration and rename implemented).
- [x] Native schedules, proposals and first-party Plugins/Calendar workspaces with
      scoped durable mutations, retained recovery context and synthetic verification;
      see `WORKSPACE-PARITY.md` for the source contracts and exact limitations.
- [ ] Finish visual/platform/locale acceptance across all workspace surfaces before
      calling this a complete Electron replacement. Do not narrow parity to chat.

Acceptance: no inert controls, automatic resends, implicit agent prompts from
Catch Up, silent draft overwrites, unsafe HTML execution or Electron/backend
disruption. Unsupported backend workflows stay gated. `CHAT-PARITY.md` records
the existing chat-surface inventory.
