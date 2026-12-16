//! Native ports of Electron's decorative loading shaders. Never owns service or
//! collection progress. Only the background is shaded, so controls survive a GPU fallback.
use crate::{State, appearance::Mode};
use rune::{El, ElementShader, el};

#[derive(Default)]
pub struct Motion { paused_at: Option<f64>, offset: f64 }
impl Motion {
    pub fn paused(&self) -> bool { self.paused_at.is_some() }
    pub fn toggle(&mut self, now: f64) {
        if let Some(at) = self.paused_at.take() { self.offset -= now - at; }
        else { self.paused_at = Some(now); }
    }
    pub(crate) fn timing(&self, reduced: bool, visible: bool, base: f32) -> (bool, f32) {
        if reduced { return (false, base); }
        (visible && !self.paused(), base + (self.offset + self.paused_at.unwrap_or_default()) as f32)
    }
}

pub fn background(s: &State, startup: bool, reduced: bool) -> El {
    let t = s.preferences.theme();
    let (motion, source, base, ground, secondary) = if startup {
        (&s.startup_loom, include_str!("loading/startup.wgsl"), 18.0, t.ground, t.muted)
    } else {
        (&s.plugins.calendar_view.loom, include_str!("loading/calendar.wgsl"), 3.4, t.surface, t.working)
    };
    let (animate, offset) = motion.timing(reduced, s.window_visible, base);
    let shader = ElementShader::new(source).clock(animate)
        .uniform_color(ground).uniform_color(t.accent).uniform_color(secondary)
        .uniform_f32(if s.preferences.mode == Mode::Light { 1.0 } else { 0.0 })
        .uniform_f32(offset);
    el().key(if startup { "startup-loom" } else { "calendar-loom" }).a11y_hidden()
        .absolute(0.0, 0.0).w_full().h_full().fill(ground).shader(shader)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{App, AppSpec, Env, Runtime};
    fn fixture(startup: bool) -> State {
        let mut s = crate::initial(); s.demo = true; s.replay_mode = false;
        s.preferences = Default::default();
        s.shell.load_icons(std::sync::Arc::new(|| {}));
        if startup { s.startup = crate::startup::fixture(); }
        else {
            s.plugins.visible = true;
            s.plugins.data = Some(crate::plugins::decode(serde_json::json!({"plugins":[{"id":"calendar","enabled":true,"available":true,"reason":null,"timezone":"UTC"}]})).unwrap());
            let w = &mut s.plugins.calendar_view; w.visible = true; w.refreshing = true;
            w.request = Some(crate::calendar::Request { from: "2026-12-13".into(), to: "2026-12-19".into(), timezone: "UTC".into(), projects: vec![] });
        }
        s
    }
    fn tap(rt: &mut Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(0.016); rt.frame(0.016);
    }
    #[test] fn pause_holds_the_current_pose_and_resume_excludes_paused_time() {
        let mut motion = Motion::default();
        assert_eq!(motion.timing(false, true, 3.4), (true, 3.4));
        motion.toggle(10.0);
        assert_eq!(motion.timing(false, true, 3.4), (false, 13.4));
        motion.toggle(30.0);
        let (running, offset) = motion.timing(false, true, 3.4);
        assert!(running); assert!((30.0 + offset - 13.4).abs() < 0.0001);
        assert_eq!(motion.timing(true, true, 3.4), (false, 3.4));
        assert!(!motion.timing(false, false, 3.4).0);
    }
    #[test] fn loaders_keep_controls_and_pause_without_changing_service_or_collection_state() {
        for startup in [true, false] {
            let mut rt = Runtime::new(fixture(startup), crate::ui::view, (1440.0, 940.0), Env::new(true, 1.0));
            for _ in 0..3 { rt.frame(0.016); }
            let key = if startup { "startup-loom-pause" } else { "calendar-loom-pause" };
            assert!(rt.find(if startup { "startup-loom" } else { "calendar-loom" }).is_some());
            if startup { assert!(rt.find("open-startup-log").is_some()); }
            tap(&mut rt, key);
            assert!(if startup { rt.state.startup_loom.paused() } else { rt.state.plugins.calendar_view.loom.paused() });
            tap(&mut rt, key);
            assert!(!if startup { rt.state.startup_loom.paused() } else { rt.state.plugins.calendar_view.loom.paused() });
            assert!(rt.state.composer.outgoing.is_empty());
            assert!(!rt.state.plugins.calendar_collection.dispatching);
            assert!(!rt.state.startup.status().ready);
        }
    }
    #[test] fn reduced_motion_keeps_both_weaves_static_and_hidden_windows_disable_clocks() {
        for startup in [true, false] {
            let mut rt = Runtime::new(fixture(startup), crate::ui::view, (1440.0, 940.0), Env::new(true, 1.0));
            rt.set_system_reduced_motion(true);
            for _ in 0..60 { rt.frame(0.016); }
            assert!(rt.find(if startup { "startup-loom" } else { "calendar-loom" }).is_some());
            assert!(rt.find(if startup { "startup-loom-pause" } else { "calendar-loom-pause" }).is_none());
            assert!(!rt.animating(), "reduced-motion loader must go idle");
            let mut s = fixture(startup); s.window_visible = false;
            let mut hidden = Runtime::new(s, crate::ui::view, (1440.0, 940.0), Env::new(true, 1.0));
            for _ in 0..60 { hidden.frame(0.016); }
            assert!(!hidden.animating(), "hidden loader must not drive the animation clock");
        }
    }
    #[test] fn idle_and_disabled_calendar_do_not_mount_a_loading_shader() {
        for disabled in [true, false] {
            let mut s = fixture(false);
            if disabled { s.plugins.data = None; }
            else { s.plugins.calendar_view.refreshing = false; }
            let mut rt = Runtime::new(s, crate::ui::view, (1440.0, 940.0), Env::new(true, 1.0));
            rt.frame(0.0);
            assert!(rt.find("calendar-loom").is_none());
            assert!(rt.find("calendar-empty").is_some());
        }
    }
    // Opt-in GPU compilation + visual evidence, using synthetic state only.
    // THREADDECK_LOADING_SNAPSHOT=/tmp/opencode/loom cargo test loading_previews -- --ignored --nocapture
    #[test] #[ignore]
    fn loading_previews() {
        let directory = std::env::var("THREADDECK_LOADING_SNAPSHOT").expect("set a snapshot output directory");
        std::fs::create_dir_all(&directory).unwrap();
        for (name, initial) in [
            ("startup", (|| fixture(true)) as fn() -> State),
            ("calendar", (|| fixture(false)) as fn() -> State),
            ("startup-light", (|| { let mut s = fixture(true); s.preferences.mode = Mode::Light; s }) as fn() -> State),
            ("calendar-light", (|| { let mut s = fixture(false); s.preferences.mode = Mode::Light; s.plugins.calendar_view.refreshing = false; s.plugins.calendar_view.busy = true; s }) as fn() -> State),
        ] {
            let mut spec = AppSpec::new("Loading shader parity", (1440.0, 940.0), initial, crate::ui::view);
            spec.fonts = &[include_bytes!("../../../public/fonts/JetBrainsMono-Regular.woff2")];
            spec.families = ("JetBrains Mono", "JetBrains Mono");
            App::new(spec).srgb_blend(true).args(vec!["--snap".into(), format!("{directory}/{name}.png"), "--scale".into(), "1".into(), "--at".into(), "0.3".into(), "--fps".into(), "10".into()]).run();
        }
    }
}
