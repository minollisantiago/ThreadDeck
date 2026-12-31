# Chat input and scroll-to-latest UI

## Scope

Source-matched presentation of the Electron composer and floating latest-message
button. Backend submission, upload, microphone host, durable uncertainty guards,
draft persistence and reviewed stop/model/storage actions retain their existing
implementations. Unfinished Vim/research edits are excluded from the preview.

Reference: `src/chat/composer.tsx`, `pane.tsx`, `workspace.css`, `slash-picker.tsx`,
`slash.css`, `audio-recorder.tsx` and `audio.css`, plus the supplied screenshot.
`scripts/capture-composer-reference.mjs` records production renderer values using
the same isolated fixture exported by `scripts/verify-composer-ui.mjs`.

## Presentation changes

- Left: attach, session model with CPU/chevron, variant/thinking effort with
  chevron. Right: expand, working-session Stop, microphone, primary Send/Queue.
- The direct-child toolbar gap is 9px, model/variant gap 3px, toolbar padding
  10px. Controls are vertically centered, not all forced into a 34px square.
  Measured targets: attach 31×31, expand 30×30, mic/send 34×34, model controls
  33.05px tall. The source models in the fixture measure 129px and 75px wide.
- Exact Lucide vector paths, source icon sizes, active/disabled colors, 8px
  toolbar radii and 6px model-control radii. Model hover uses the source hover
  surface; microphone hover also brightens its glyph. Plain attach/expand/send
  buttons do not acquire invented hover backgrounds or hover tooltips.
- Model, effort, expand, microphone and latest-button tooltips use the source
  top-side styling, 350ms delay and 300ms warm interval. Expand includes its
  Ctrl P · P keycap. No extra tooltip animation is introduced.
- The separate `/` and Queue toolbar buttons are removed. Commands and skills
  remain slash invocations in the actual draft; inline suggestions occupy the
  composer above the editor, like Electron, rather than a separate command
  modal. Selection only inserts text; it never sends.
- While working, the primary action is Queue except for skills/session controls,
  which remain Send. Explicit Send now / interrupt and Ctrl+Enter remain
  available; Ctrl+Shift+Enter continues to request queue delivery. Existing
  capability, stale-data, attachment and uncertain-delivery guards still apply.
- The placeholder and compact keyboard hint match Electron. The collapsed
  Upload storage entry opens the existing guarded native storage flow, rather
  than bypassing its cleanup protections. Expanded Vim/editor behavior is not
  replaced as part of this presentation pass.
- Scroll to latest is now a centered 36×36 icon button, 12px above the composer,
  with source rule, surface, accent arrow, shadow and tooltip. Its measured
  effective radius is 8px: `.chat-pane button` overrides the earlier circle rule
  in production CSS. Activating it keeps the existing tail-scroll/reset logic.

## Reference values, not native acceptance

At 1440×940, with the fixture model `gpt-6.1-sol` / `medium`, the Electron composer
box is 828×125px, toolbar 54px tall. Busy status adds 31.25px above the textarea.
The compact section includes the keyboard hint, collapsed upload-storage entry
and bottom padding. Chromium/native font rasterization and keycap rendering may
still differ; those are not established as pixel-identical.

The user requested **no further verification for this run**, opting to test the
preview manually. A Windows build was produced, but the native UI acceptance
script was **not run**. Its scenarios are available for a later requested run.
Earlier scoped compile/tests completed before that instruction; they are not a
claim of Windows visual, microphone or real-chat acceptance for this preview.
