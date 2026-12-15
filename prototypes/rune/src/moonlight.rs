//! On-demand scenes in the document slot. The two still layers double as the
//! resting pose while the GPU is warming up or the CPU renderer is in use.
use crate::{State, appearance::SceneChoice, shell};
use rune::{Color, El, ElementShader, Image, ImageCache, SurfaceFit, TextStyle, Tx, el, row, text};

struct Artwork {
    name: &'static str,
    description: &'static str,
    landscape: &'static [u8],
    owl: &'static [u8],
    landscape_shader: &'static str,
    owl_shader: &'static str,
    // Top left and side length in the landscape's 2000 × 1000 coordinate space.
    perch: [f32; 3],
}

impl SceneChoice {
    fn artwork(self) -> &'static Artwork {
        match self {
            Self::MoonlitGrove => &Artwork {
                name: "Moonlit Grove",
                description: "Hush the owl watches a pale moth over a moonlit forest lake",
                landscape: include_bytes!("../assets/moonlight/grove.jpg"),
                owl: include_bytes!("../assets/moonlight/hush.png"),
                landscape_shader: include_str!("moonlight/grove.wgsl"),
                owl_shader: include_str!("moonlight/hush.wgsl"),
                perch: [1020.0, 738.0 - 184.0 * 232.0 / 256.0, 184.0],
            },
            Self::Wispwood => &Artwork {
                name: "Wispwood",
                description: "Dark, bright-eyed Hush grips a mossy branch above glowing leaves and butterflies in the mist",
                landscape: include_bytes!("../assets/moonlight/wispwood.jpg"),
                owl: include_bytes!("../assets/moonlight/sentry.png"),
                landscape_shader: include_str!("moonlight/wispwood.wgsl"),
                owl_shader: include_str!("moonlight/sentry.wgsl"),
                perch: [910.0, 192.0, 512.0],
            },
        }
    }
}

pub struct Scene {
    choice: SceneChoice,
    landscape: Image,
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
        s.moonlight.get_or_insert_with(|| Scene::load(cache, s.preferences.scene, tx.t()));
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
    fn load(cache: &ImageCache, choice: SceneChoice, now: f64) -> Self {
        let art = choice.artwork();
        Self {
            choice, landscape: cache.load(art.landscape), hush: cache.load(art.owl),
            size: [0.0; 2], started: now, paused_at: None,
        }
    }

    fn picker(&self) -> El {
        let mut picker = row().role("group").label("Scenes").gap(2.0).padding(3.0)
            .fill(Color::BLACK.alpha(0.60)).radius(17.0).pin(Some(14.0), Some(14.0), None, None);
        for (key, choice) in [("scene-grove", SceneChoice::MoonlitGrove), ("scene-wispwood", SceneChoice::Wispwood)] {
            let selected = self.choice == choice;
            let name = choice.artwork().name;
            let fill = Color::WHITE.alpha(if selected { 0.21 } else { 0.0 });
            picker = picker.child(el().key(key).role("button").label(name).a11y_selected(selected)
                .focusable(true).focus_ring(2.0, 1.0, Color::WHITE).h(28.0).px(11.0).center().radius(14.0)
                .fill(fill).hover_fill(if selected { fill } else { Color::WHITE.alpha(0.10) })
                .child(text(name).font(TextStyle::new(12.0, 500.0)).color(Color::WHITE))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    let (Some(scene), Some(cache)) = (&mut s.moonlight, &s.shell.cache) else { return; };
                    if scene.choice == choice { return; }
                    let mut next = Self::load(cache, choice, tx.t());
                    next.size = scene.size;
                    next.paused_at = scene.paused_at.map(|_| next.started);
                    *scene = next;
                    s.preferences.scene = choice;
                    s.save_preferences();
                }));
        }
        picker
    }

    pub fn view(&self, s: &State, reduced: bool) -> El {
        let art = self.choice.artwork();
        let animate = !reduced && s.window_visible && self.paused_at.is_none();
        // Rune supplies animation time only while clock(true) is active.
        let offset = if reduced || !s.window_visible { 0.0 } else { self.paused_at.unwrap_or_default() - self.started };
        let shader = |src: &'static str| ElementShader::new(src).clock(animate).uniform_f32(offset as f32);
        let top = if self.size[0] < 328.0 { 56.0 } else { 14.0 };
        let mut controls = row().gap(6.0).pin(None, Some(top), Some(14.0), None);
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

        // Apply the landscape's centered SurfaceFit::Fill crop to Hush too.
        let [width, height] = self.size;
        let unit = (width / 2000.0).max(height / 1000.0);
        let [left, top, side] = art.perch;
        let owl = el().key("moonlight-hush").a11y_hidden().frame_motion(rune::Anim::INSTANT)
            .absolute(width * 0.5 + (left - 1000.0) * unit, height * 0.5 + (top - 500.0) * unit)
            .size(side * unit, side * unit).pixels(self.hush.pixels())
            .shader(shader(art.owl_shader));
        el().key("moonlight-workspace").role("region").label(art.name)
            .w_full().h_full().radius(14.0).clip_rounded(14.0).fill(Color::BLACK)
            .on_layout(|s: &mut State, [_, _, w, h]| {
                if let Some(scene) = &mut s.moonlight { scene.size = [w, h]; }
            })
            .child(el().key("moonlight-landscape").w_full().h_full()
                .role("img").label(art.description)
                .pixels_fit(self.landscape.pixels(), SurfaceFit::Fill)
                .shader(shader(art.landscape_shader)))
            .child(owl).child(self.picker()).child(controls)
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
    fn switching_keeps_pause_and_remembers_the_scene_after_close() {
        let mut rt = workspace(false);
        tap(&mut rt, "rail-moonlight");
        let original = rt.presented("moonlight-hush").unwrap().0;
        tap(&mut rt, "moonlight-pause");
        tap(&mut rt, "scene-wispwood");
        let sentry = rt.presented("moonlight-hush").unwrap().0;
        assert!(sentry[2] > original[2]);
        assert!(rt.state.moonlight.as_ref().unwrap().paused_at.is_some());
        tap(&mut rt, "moonlight-close");
        tap(&mut rt, "rail-moonlight");
        assert_eq!(rt.presented("moonlight-hush").unwrap().0, sentry);
        tap(&mut rt, "scene-grove");
        assert_eq!(rt.presented("moonlight-hush").unwrap().0, original);
    }

    #[test]
    fn reduced_motion_keeps_artwork_and_navigation_without_playback() {
        let mut rt = workspace(true);
        tap(&mut rt, "rail-moonlight");
        tap(&mut rt, "scene-wispwood");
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
