//! Shared by the main client and the isolated app-preview executable.
use rune::{Cx, El};

// Rune's restored Win32 frame keeps the native sides and bottom only. Paint
// the missing edge above modal backdrops without moving the caption controls.
pub fn with_top_edge<S: 'static>(root: El, cx: &Cx<S>, color: rune::Color) -> El {
    if cx.is_full_screen() || cx.is_maximized() { return root; }
    let color = cx.system_contrast().map_or(color, |theme| theme.text);
    root.child(rune::rule(0.5, color).absolute(0.0, 0.0).w_full().a11y_hidden())
}
