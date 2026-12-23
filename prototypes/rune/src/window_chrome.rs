//! Themed content around Rune's native-caption integration, not a second HWND
//! frame. Keep Rune's controls: Snap hit-testing, UIA and guarded user-close all
//! depend on them. Do not replace them with ordinary on_press widgets.
use crate::State;
use rune::{Cx, El, TextStyle, col, el, row, text};

pub const HEIGHT: f32 = 38.0; // electron/app-chrome.css
pub fn enabled() -> bool { cfg!(target_os = "windows") && !std::env::args().any(|arg| arg == "--native-chrome") }

// Rune's restored Win32 frame keeps the native sides and bottom only. Paint
// the missing edge above modal backdrops without moving the caption controls.
pub fn with_top_edge<S: 'static>(root: El, cx: &Cx<S>, color: rune::Color) -> El {
    if cx.is_full_screen() || cx.is_maximized() { return root; }
    let color = cx.system_contrast().map_or(color, |theme| theme.text);
    root.child(rune::rule(0.5, color).absolute(0.0, 0.0).w_full().a11y_hidden())
}

pub fn frame(s: &State, cx: &mut Cx<State>, body: El) -> El {
    let t = s.preferences.theme(); let contrast = cx.system_contrast();
    let ground = contrast.map_or(t.ground, |theme| theme.window);
    let ink = contrast.map_or(if s.window_focused { t.muted } else { t.subtle }, |theme| theme.text);
    cx.caption_color(ink);
    let insets = cx.chrome_insets();
    // Fullscreen is OS-confirmed, not an optimistic application toggle. Rune
    // hides its caption controls in the same state, so reclaim the entire band.
    let band = if cx.is_full_screen() { el().key("desktop-titlebar").h(0.0).a11y_hidden() } else {
        row().key("desktop-titlebar").role("region").label("ThreadDeck window title bar").w_full().h(HEIGHT).min_h(HEIGHT).center_y()
            .pl(14.0 + insets.leading).pr(insets.trailing).gap(8.0).fill(ground).window_drag()
            .child(crate::shell::icon(s, "Brand", 14.0, contrast.map_or(t.ink, |theme| theme.text)).a11y_hidden())
            .child(text("ThreadDeck").font(TextStyle::new(10.0, 400.0)).color(ink).unselectable())
            .child(text(if s.controls.info.is_some() && !s.controls.supports("prompt") { "CHAT OFF" } else { "LOCAL" })
                .key("desktop-local-status").font(TextStyle::new(8.0, 400.0)).color(contrast.map_or(t.subtle, |theme| theme.text)).pl(4.0).unselectable())
            .child(el().grow(1.0).min_w(0.0))
    };
    col().key("desktop-frame").w_full().h_full().fill(ground).child(band)
        .child(el().key("desktop-client-area").w_full().grow(1.0).min_h(0.0).child(body))
}

#[cfg(test)] mod tests {
    use super::*;
    use rune::{Env, Runtime};
    fn runtime() -> Runtime<State> {
        let mut rt = Runtime::new(crate::initial(), |s, cx| frame(s, cx, el().key("client-content").w_full().h_full()), (960.0, 800.0), Env::new(true, 1.25));
        rt.set_system_reduced_motion(true); rt
    }
    #[test] fn titlebar_reserves_a_real_band_and_keeps_content_below_it() {
        let mut rt = runtime(); rt.frame(0.0);
        assert_eq!(rt.presented("desktop-titlebar").unwrap().0, [0.0, 0.0, 960.0, HEIGHT]);
        assert_eq!(rt.presented("client-content").unwrap().0, [0.0, HEIGHT, 960.0, 800.0 - HEIGHT]);
    }
    #[test] fn confirmed_fullscreen_reclaims_the_band_and_restore_recreates_it() {
        let mut rt = runtime(); rt.frame(0.0); rt.set_full_screen(true); rt.frame(0.016);
        assert_eq!(rt.presented("client-content").unwrap().0, [0.0, 0.0, 960.0, 800.0]);
        rt.set_full_screen(false); rt.frame(0.016); assert_eq!(rt.presented("client-content").unwrap().0[1], HEIGHT);
    }
}
