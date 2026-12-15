//! Shared secondary-sidebar sizing, matching Electron's bounds and keyboard step.
use crate::State;
use rune::{Anim, Cursor, Drag, El, Key, Orientation, Phase, Tx, el};

pub const MIN: f32 = 430.0;
pub fn maximum(viewport: f32) -> f32 { ((viewport - 88.0) * 0.3).floor().max(MIN) }
pub fn width(saved: Option<f32>, viewport: f32) -> f32 {
    saved.filter(|n| n.is_finite()).unwrap_or(MIN).clamp(MIN, maximum(viewport))
}
fn set(s: &mut State, value: f32, viewport: f32, persist: bool) {
    s.preferences.sidebar_width = Some(width(Some(value), viewport));
    if persist { s.save_preferences(); }
}
pub fn handle(s: &State, viewport: f32) -> El {
    let current = width(s.preferences.sidebar_width, viewport);
    let t = s.preferences.theme();
    el().key("sidebar-resizer").role("separator").label("Resize sidebar")
        .orientation(Orientation::Vertical).range_value(current as f64, MIN as f64, maximum(viewport) as f64)
        .focusable(true).w(12.0).h_full().radius(5.0).cursor(Cursor::ResizeColumn)
        .hover_fill(t.rule).hover_motion(Anim::INSTANT, Anim::INSTANT).focus_ring(2.0, -2.0, t.ink)
        .on_drag(move |s: &mut State, drag: &mut Drag, _: &mut Tx| {
            match drag.phase {
                Phase::Down => { drag.data = width(s.preferences.sidebar_width, viewport); s.shell.sidebar_resizing = true; }
                Phase::Move => set(s, drag.data + drag.dx, viewport, false),
                Phase::Up => { s.shell.sidebar_resizing = false; set(s, drag.data + drag.dx, viewport, true); }
            }
        })
        .on_key(move |s: &mut State, event, _| {
            let step = match event.key { Key::Left => -20.0, Key::Right => 20.0, _ => return false };
            set(s, width(s.preferences.sidebar_width, viewport) + step, viewport, true);
            true
        })
        .on_set_value(move |s: &mut State, value, _| set(s, value as f32, viewport, true))
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn source_bounds_and_legacy_default() {
        assert_eq!(width(None, 1920.0), 430.0);
        assert_eq!(width(Some(900.0), 1920.0), 549.0);
        assert_eq!(width(Some(100.0), 1920.0), 430.0);
        assert_eq!(width(Some(500.0), 1200.0), 430.0);
        assert_eq!(width(Some(f32::NAN), 1920.0), 430.0);
    }
    #[test] fn viewport_clamp_does_not_replace_saved_preference() {
        let saved = Some(520.0);
        assert_eq!(width(saved, 1200.0), 430.0);
        assert_eq!(width(saved, 1920.0), 520.0);
    }
}
