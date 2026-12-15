//! A local, on-demand illustration in the document slot. Both layers keep their
//! resting poses when the renderer is still warming up or using the CPU.
use crate::{State, shell};
use rune::{Color, El, ElementShader, Image, SurfaceFit, Tx, el, row};

pub struct Scene {
    grove: Image,
    hush: Image,
    size: [f32; 2],
    started: f64,
    paused_at: Option<f64>,
}

pub fn toggle(s: &mut State, tx: &mut Tx) {
    if s.moonlight.is_some() && !s.finder.active {
        close(s, tx);
        return;
    }
    s.finder.clear();
    if s.plugins.visible || s.proposals.visible || s.schedules.visible {
        s.plugins.visible = false;
        s.schedules.visible = false;
        s.proposals.visible = false;
        crate::reading::restore(s, tx);
    }
    crate::catch_up::leave(s, tx);
    if let Some(cache) = &s.shell.cache {
        s.moonlight.get_or_insert_with(|| Scene {
            grove: cache.load(include_bytes!("../assets/moonlight/grove.jpg") as &[u8]),
            hush: cache.load(include_bytes!("../assets/moonlight/hush.png") as &[u8]),
            size: [0.0; 2],
            started: tx.t(),
            paused_at: None,
        });
        tx.focus("moonlight-close", tx.focus_visible());
    }
}

pub fn close(s: &mut State, tx: &mut Tx) {
    s.moonlight = None;
    tx.focus("rail-moonlight", tx.focus_visible());
}

fn pause(s: &mut State, tx: &mut Tx) {
    if let Some(scene) = &mut s.moonlight {
        if let Some(at) = scene.paused_at.take() {
            scene.started += tx.t() - at;
        } else {
            scene.paused_at = Some(tx.t());
        }
    }
}

fn control(key: &str, label: &str, glyph: El, callback: fn(&mut State, &mut Tx)) -> El {
    el().key(key).role("button").label(label).help(label).focusable(true)
        .size(34.0, 34.0).center().radius(17.0).fill(Color::BLACK.alpha(0.38))
        .hover_fill(Color::BLACK.alpha(0.75)).focus_ring(2.0, 2.0, Color::WHITE)
        .child(glyph).on_press(callback)
}

impl Scene {
    pub fn view(&self, s: &State, reduced: bool) -> El {
        let animate = !reduced && s.window_visible && self.paused_at.is_none();
        // Rune supplies animation time only while clock(true) is active.
        let offset = if reduced || !s.window_visible { 0.0 } else { self.paused_at.unwrap_or_default() - self.started };
        let shader = |src: &'static str| ElementShader::new(src).clock(animate).uniform_f32(offset as f32);
        let mut controls = row().gap(6.0).pin(Some(14.0), Some(14.0), None, None);
        if !reduced {
            let (label, glyph) = if self.paused_at.is_some() {
                ("Resume animation", shell::icon(s, "Play", 15.0, Color::WHITE))
            } else {
                let bar = || el().w(3.0).h(13.0).radius(1.5).fill(Color::WHITE);
                ("Pause animation", row().gap(4.0).child(bar()).child(bar()).a11y_hidden())
            };
            controls = controls.child(control("moonlight-pause", label, glyph, pause));
        }
        controls = controls.child(control("moonlight-close", "Return to conversation", shell::icon(s, "X", 16.0, Color::WHITE), close));

        // SurfaceFit::Fill crops equally on both sides. Anchor Hush's hem
        // (232 in the 256-unit cutout) to the bough at (1112, 738).
        let [width, height] = self.size;
        let unit = (width / 2000.0).max(height / 1000.0);
        let side = 184.0 * unit;
        let owl = el().key("moonlight-hush").a11y_hidden()
            .absolute(width * 0.5 + 112.0 * unit - side * 0.5, height * 0.5 + 238.0 * unit - side * (232.0 / 256.0))
            .size(side, side).pixels(self.hush.pixels())
            .shader(shader(include_str!("moonlight/hush.wgsl")));
        el().key("moonlight-workspace").role("region").label("Moonlit grove")
            .w_full().h_full().radius(14.0).clip_rounded(14.0).fill(Color::BLACK)
            .on_layout(|s: &mut State, [_, _, w, h]| {
                if let Some(scene) = &mut s.moonlight { scene.size = [w, h]; }
            })
            .child(el().key("moonlight-landscape").w_full().h_full()
                .role("img").label("Hush the owl watches a pale moth over a moonlit forest lake")
                .pixels_fit(self.grove.pixels(), SurfaceFit::Fill)
                .shader(shader(include_str!("moonlight/grove.wgsl"))))
            .child(owl).child(controls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn workspace(reduced: bool) -> Runtime<State> {
        let mut s = crate::initial();
        s.demo = true;
        s.replay_mode = false;
        s.preferences = Default::default();
        s.shell.load_icons(std::sync::Arc::new(|| {}));
        let mut rt = Runtime::new(s, crate::ui::view, (1440.0, 940.0), Env::new(true, 1.0));
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.0);
        rt
    }

    fn tap(rt: &mut Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        rt.frame(0.016);
    }

    #[test]
    fn scene_uses_document_slot_and_gives_it_back() {
        let mut rt = workspace(false);
        let thread = rt.state.thread.clone();
        assert!(rt.find("moonlight-workspace").is_none());
        let pane = rt.presented("document-host").unwrap().0;
        tap(&mut rt, "rail-moonlight");
        assert_eq!(rt.presented("moonlight-workspace").unwrap().0, pane);
        assert!(!rt.state.conversation_visible());
        tap(&mut rt, "moonlight-pause");
        let paused = rt.state.moonlight.as_ref().unwrap().paused_at.unwrap();
        rt.frame(0.2);
        tap(&mut rt, "moonlight-pause");
        let scene = rt.state.moonlight.as_ref().unwrap();
        assert!(scene.paused_at.is_none() && scene.started > paused);
        tap(&mut rt, "moonlight-close");
        assert!(rt.state.conversation_visible());
        assert_eq!(rt.state.thread, thread);
        assert!(rt.state.composer.outgoing.is_empty());
    }

    #[test]
    fn reduced_motion_keeps_artwork_and_navigation_without_playback() {
        let mut rt = workspace(true);
        tap(&mut rt, "rail-moonlight");
        let owl = rt.presented("moonlight-hush").unwrap().0;
        assert!(owl[2] > 0.0 && owl[2] == owl[3]);
        assert!(rt.find("moonlight-pause").is_none());
        tap(&mut rt, "catch-up-trigger");
        assert!(rt.state.catch_up.visible && rt.state.moonlight.is_none());
        tap(&mut rt, "rail-moonlight");
        assert!(!rt.state.catch_up.visible && rt.state.moonlight.is_some());
        tap(&mut rt, "rail-threads");
        assert!(rt.state.conversation_visible());
    }
}
