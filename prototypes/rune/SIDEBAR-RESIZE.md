# Adjustable secondary sidebar

The Rust client shares one adjustable width across Threads, Proposals, Schedules
and Calendar. Drag the 12px gutter on its right edge, or focus the separator and
use Left/Right in 20px steps. Width persists in Rust preferences only; legacy
preferences retain the 430px default. Hiding and reopening preserves the width.

Bounds match Electron `src/chat/workspace.tsx`: minimum 430px, maximum
`max(430, floor((viewportWidth - 88) * .3))`. Small windows therefore have no
additional width available. Resizing the window temporarily clamps the displayed
width without replacing the saved preference. This pass does not port Electron's
narrow-window drawer behavior.

The separator provides vertical orientation, accessible numeric bounds and
SetValue support. Dragging disables layout animation so both sidebar and main
pane follow the pointer. Existing show/hide animation remains unchanged.

Scoped workspace tests cover sizing bounds, legacy defaults, viewport clamping,
real pointer dragging and hide/reopen retention. Windows build succeeds; native
visual and physical-pointer acceptance remains for manual review.
