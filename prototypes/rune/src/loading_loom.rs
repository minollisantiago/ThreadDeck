//! Native ports of Electron's decorative loading shaders. Never owns service or
//! collection progress. Only the background is shaded, so controls survive a GPU fallback.
use crate::{State, appearance::Mode};
use rune::{El, ElementShader, Live, Phase, el};

// Exponential retargeting is the closed form of Electron's
// `value += (target - value) * (1 - exp(-dt * 7))`.
// Live uniforms let the GPU ease between input events without rebuilding the UI per frame.
struct PointerWarp { from: Live<[f32; 4]>, target: Live<[f32; 4]>, rest: [f32; 4], rate: f64 }
impl PointerWarp {
    fn new(rest: [f32; 4], rate: f64) -> Self {
        Self { from: Live::new(rest), target: Live::new(rest), rest, rate }
    }
    fn sample(&self, now: f64) -> [f32; 3] {
        let from = self.from.get(); let target = self.target.get();
        let ease = 1.0 - (-self.rate * (now - f64::from(target[3])).max(0.0)).exp() as f32;
        std::array::from_fn(|i| from[i] + (target[i] - from[i]) * ease)
    }
    fn retarget(&self, value: [f32; 3], now: f64) {
        if self.target.get()[..3] == value { return; }
        let current = self.sample(now);
        self.from.set([current[0], current[1], current[2], 0.0]);
        self.target.set([value[0], value[1], value[2], now as f32]);
    }
    fn reset(&self) {
        self.from.set(self.rest); self.target.set(self.rest);
    }
}

pub struct Motion {
    paused_at: Option<f64>, offset: f64, pointer: PointerWarp,
    eye_center: [f32; 2], gaze: PointerWarp,
}
impl Default for Motion {
    fn default() -> Self {
        Self { paused_at: None, offset: 0.0, pointer: PointerWarp::new([0.5, 0.5, 0.0, 0.0], 7.0),
            eye_center: [0.0; 2], gaze: PointerWarp::new([0.0; 4], 22.0) }
    }
}
impl Motion {
    pub fn startup_mark(&self, mark: El, reduced: bool, visible: bool) -> El {
        let (animate, offset) = self.timing(reduced, visible, 0.0);
        mark.on_layout_tx(|s: &mut State, [x, y, w, h], tx| {
            s.startup_loom.eye_center = [x + w * 0.5, y + h * 75.3 / 128.0];
            tx.live_only();
        }).shader(ElementShader::new(include_str!("loading/startup-mark.wgsl")).clock(animate)
            .uniform_f32(offset).uniform_f32(if reduced { 1.0 } else { 0.0 })
            .live_vec4(&self.gaze.from).live_vec4(&self.gaze.target).uniform_f32(self.gaze.rate as f32))
    }
    fn look_at(&self, [x, y]: [f32; 2], now: f64) {
        // In the 128-unit brand artwork, both pupils have 5.25 units of safe travel.
        let dx = x - self.eye_center[0];
        let dy = y - self.eye_center[1];
        let scale = 5.25 / (dx * dx + dy * dy + 90.0 * 90.0).sqrt();
        self.gaze.retarget([dx * scale, dy * scale, 0.0], self.pointer_time(now));
    }
    pub fn paused(&self) -> bool { self.paused_at.is_some() }
    pub fn toggle(&mut self, now: f64) {
        if let Some(at) = self.paused_at.take() { self.offset -= now - at; }
        else { self.paused_at = Some(now); }
    }
    pub(crate) fn timing(&self, reduced: bool, visible: bool, base: f32) -> (bool, f32) {
        if reduced { return (false, base); }
        (visible && !self.paused(), base + (self.offset + self.paused_at.unwrap_or_default()) as f32)
    }
    fn pointer_time(&self, now: f64) -> f64 { self.offset + self.paused_at.unwrap_or(now) }
    fn move_pointer(&self, x: f32, y: f32, width: f32, height: f32, now: f64) {
        let target = self.pointer.target.get();
        self.pointer.retarget([(x / width.max(1.0)).clamp(0.0, 1.0), 1.0 - (y / height.max(1.0)).clamp(0.0, 1.0), target[2]], self.pointer_time(now));
    }
    fn press_pointer(&self, now: f64) {
        let target = self.pointer.target.get();
        self.pointer.retarget([target[0], target[1], 1.0], self.pointer_time(now));
    }
    pub fn release_pointer(&self, now: f64) {
        let target = self.pointer.target.get();
        self.pointer.retarget([target[0], target[1], 0.0], self.pointer_time(now));
    }
}

pub fn startup_input(view: El, reduced: bool) -> El {
    view.on_pointer_move_local(move |s: &mut State, p, tx| {
        if !reduced && s.window_visible && s.window_focused && !s.startup_loom.paused() {
            s.startup_loom.move_pointer(p.x, p.y, p.w, p.h, tx.t());
            if !p.touch() { s.startup_loom.look_at([p.window_x, p.window_y], tx.t()); }
        }
        tx.live_only();
    }).on_hover_change(|s: &mut State, inside, tx| {
        if !inside { s.startup_loom.gaze.retarget([0.0; 3], s.startup_loom.pointer_time(tx.t())); }
        tx.live_only();
    }).on_drag(move |s: &mut State, d, tx| {
        // Capture belongs to the non-control startup surface only. Rune delivers Up
        // for release outside the window, Escape, focus loss and pointer cancellation.
        if d.phase == Phase::Up { s.startup_loom.release_pointer(tx.t()); }
        else if !reduced && s.window_visible && s.window_focused && !s.startup_loom.paused() {
            s.startup_loom.move_pointer(d.x, d.y, d.w, d.h, tx.t());
            if !d.touch() { s.startup_loom.look_at(d.window_point(), tx.t()); }
            if d.phase == Phase::Down { s.startup_loom.press_pointer(tx.t()); }
        }
        tx.live_only();
    }).child(el().key(if reduced { "startup-pointer-reduced" } else { "startup-pointer-active" }).size(0.0, 0.0).a11y_hidden()
        .on_mount(|s: &mut State, tx| { s.startup_loom.pointer.reset(); s.startup_loom.gaze.reset(); tx.live_only(); }))
}

pub fn background(s: &State, startup: bool, reduced: bool) -> El {
    if !startup{return calendar_background(s,&s.plugins.calendar_view.loom,reduced,"calendar-loom",(0.0,0.0));}
    let t = s.preferences.theme();
    let motion=&s.startup_loom;
    let (animate, offset) = motion.timing(reduced, s.window_visible, 18.0);
    let shader = ElementShader::new(include_str!("loading/startup.wgsl")).clock(animate)
        .uniform_color(t.ground).uniform_color(t.accent).uniform_color(t.muted)
        .uniform_f32(if s.preferences.mode == Mode::Light { 1.0 } else { 0.0 })
        .uniform_f32(offset);
    let shader = if reduced {
        shader.uniform_vec4([0.5, 0.5, 0.0, 0.0]).uniform_vec4([0.5, 0.5, 0.0, 0.0])
    } else { shader.live_vec4(&motion.pointer.from).live_vec4(&motion.pointer.target) };
    el().key("startup-loom").a11y_hidden()
        .absolute(0.0, 0.0).w_full().h_full().fill(t.ground).shader(shader)
}

/// Calendar and the new-conversation empty state share one shader implementation,
/// but keep independent pause clocks. A zero mask leaves calendar presentation intact.
pub fn calendar_background(s:&State,motion:&Motion,reduced:bool,key:&str,mask:(f32,f32))->El{
    let t=s.preferences.theme();
    let visible=s.window_visible&&(key!="conversation-empty-loom"||(!s.plugins.visible&&!s.proposals.visible&&!s.schedules.visible&&!s.finder.active&&!s.preview.open&&!s.composer.expanded&&s.moonlight.is_none()&&!(s.catch_up.tab_open&&s.catch_up.visible)));
    let(animate,offset)=motion.timing(reduced,visible,3.4);
    let shader=ElementShader::new(include_str!("loading/calendar.wgsl")).clock(animate)
        .uniform_color(t.surface).uniform_color(t.accent).uniform_color(t.working)
        .uniform_f32(if s.preferences.mode==Mode::Light{1.0}else{0.0}).uniform_f32(offset).uniform_f32(mask.0).uniform_f32(mask.1);
    el().key(key).a11y_hidden().absolute(0.0,0.0).w_full().h_full().fill(t.surface).shader(shader)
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
    fn startup_runtime(reduced: bool) -> Runtime<State> {
        let mut rt = Runtime::new(fixture(true), crate::ui::view, (1440.0, 940.0), Env::new(true, 1.0));
        rt.set_system_reduced_motion(reduced); for _ in 0..3 { rt.frame(0.016); } rt
    }
    #[test] fn exponential_pointer_and_hold_easing_matches_electron_and_retargets_without_a_jump() {
        let motion = Motion::default();
        motion.move_pointer(800.0, 100.0, 1000.0, 500.0, 0.0); motion.press_pointer(0.0);
        let actual = motion.pointer.sample(0.1);
        let ease = 1.0 - (-0.7_f32).exp();
        assert!((actual[0] - (0.5 + 0.3 * ease)).abs() < 0.00001);
        assert!((actual[1] - (0.5 + 0.3 * ease)).abs() < 0.00001);
        assert!((actual[2] - ease).abs() < 0.00001);
        motion.move_pointer(-50.0, 800.0, 1000.0, 500.0, 0.1);
        assert_eq!(motion.pointer.sample(0.1), actual);
        assert_eq!(&motion.pointer.target.get()[..3], &[0.0, 0.0, 1.0]);
        motion.release_pointer(0.2);
        assert_eq!(motion.pointer.target.get()[2], 0.0);
        assert!(motion.pointer.sample(0.4)[2] < motion.pointer.sample(0.2)[2]);
    }
    #[test] fn mouse_coordinates_follow_the_surface_after_resize_and_do_not_rebuild_the_tree() {
        // Isolate the live-input path from unrelated image/layout completion in the shell.
        let mut rt = Runtime::new(fixture(true), |s, cx| {
            let reduced = cx.is_reduced_motion();
            startup_input(el().w_full().h_full().child(background(s, true, reduced)), reduced)
        }, (1440.0, 940.0), Env::new(true, 1.0));
        rt.check_live_only(false); // Exclude Rune's debug-only sampled verification rebuilds.
        rt.frame(0.016); rt.frame(0.016);
        rt.pointer_move(1200.0, 235.0); for _ in 0..10 { rt.frame(0.016); }
        let commits = rt.present_view_commits();
        for i in 0..20 { rt.pointer_move(1200.0 + i as f32, 235.0); rt.frame(0.016); }
        assert_eq!(rt.present_view_commits(), commits, "pointer motion updates live uniforms only");
        let target = rt.state.startup_loom.pointer.target.get();
        assert!((target[0] - 1219.0 / 1440.0).abs() < 0.00001); assert!((target[1] - 0.75).abs() < 0.00001);
        rt.set_viewport((1080.0, 680.0), 2.0); rt.frame(0.016);
        rt.pointer_move(270.0, 170.0); rt.frame(0.016);
        assert_eq!(&rt.state.startup_loom.pointer.target.get()[..3], &[0.25, 0.75, 0.0]);
    }
    #[test] fn holding_warps_the_background_and_release_outside_cancel_and_blur_clear_pressure() {
        for end in 0..3 {
            let mut rt = startup_runtime(false);
            rt.pointer_down(1100.0, 470.0); rt.frame(0.016);
            assert_eq!(rt.state.startup_loom.pointer.target.get()[2], 1.0);
            rt.pointer_move(1600.0, -40.0); rt.frame(0.1);
            assert_eq!(&rt.state.startup_loom.pointer.target.get()[..2], &[1.0, 1.0]);
            match end { 0 => { rt.pointer_up(1600.0, -40.0); }, 1 => { rt.cancel_pointer(); }, _ => { rt.window_focus(false); } }
            rt.frame(0.016);
            assert_eq!(rt.state.startup_loom.pointer.target.get()[2], 0.0, "ending {end}");
            assert!(rt.state.composer.outgoing.is_empty()); assert!(!rt.state.startup.status().ready);
        }
    }
    #[test] fn startup_buttons_do_not_start_a_press_warp_or_lose_their_normal_actions() {
        let mut rt = startup_runtime(false);
        let (x, y) = rt.find("startup-loom-pause").unwrap();
        rt.pointer_down(x, y); rt.frame(0.016);
        assert_eq!(rt.state.startup_loom.pointer.target.get()[2], 0.0);
        rt.pointer_up(x, y); rt.frame(0.016); assert!(rt.state.startup_loom.paused());
        tap(&mut rt, "startup-loom-pause"); assert!(!rt.state.startup_loom.paused());
        let (x, y) = rt.find("open-startup-log").unwrap();
        rt.pointer_down(x, y); rt.frame(0.016);
        assert_eq!(rt.state.startup_loom.pointer.target.get()[2], 0.0);
        rt.cancel_pointer(); rt.frame(0.016); // Do not launch an external log viewer in tests.
    }
    #[test] fn native_titlebar_and_disabled_retry_are_excluded_from_press_distortion() {
        let mut s = fixture(true);
        s.startup = crate::startup::fixture_status(crate::startup::Status { error: Some("Synthetic startup failure".into()), ..Default::default() });
        let mut rt = Runtime::new(s, |s, cx| {
            let body = crate::startup::view(s, cx.is_reduced_motion()).unwrap();
            crate::window_chrome::frame(s, cx, body)
        }, (1440.0, 940.0), Env::new(true, 1.0));
        for _ in 0..3 { rt.frame(0.016); }
        for key in ["desktop-titlebar", "retry-desktop-startup"] {
            let (x, y) = rt.find(key).unwrap(); rt.pointer_down(x, y); rt.frame(0.016);
            assert_eq!(rt.state.startup_loom.pointer.target.get()[2], 0.0, "{key}");
            rt.cancel_pointer(); rt.frame(0.016);
        }
        // Local shader coordinates exclude the titlebar, including at non-1x DPI.
        rt.pointer_move(360.0, 38.0 + 902.0 * 0.25); rt.frame(0.016);
        assert_eq!(&rt.state.startup_loom.pointer.target.get()[..2], &[0.25, 0.75]);
    }
    #[test] fn reduced_motion_disables_input_and_clears_a_hold_when_changed_live() {
        let mut rt = startup_runtime(false);
        rt.pointer_down(1100.0, 470.0); rt.frame(0.1);
        rt.set_system_reduced_motion(true); for _ in 0..3 { rt.frame(0.016); }
        assert_eq!(rt.state.startup_loom.pointer.target.get(), [0.5, 0.5, 0.0, 0.0]);
        rt.pointer_move(1200.0, 100.0); rt.pointer_up(1200.0, 100.0); rt.frame(0.016);
        assert_eq!(rt.state.startup_loom.pointer.target.get(), [0.5, 0.5, 0.0, 0.0]);
        for _ in 0..60 { rt.frame(0.016); }
        assert!(!rt.animating());
        rt.set_system_reduced_motion(false); rt.frame(0.016);
        assert_eq!(rt.state.startup_loom.pointer.target.get()[2], 0.0);
    }
    #[test] fn pointer_easing_uses_the_same_pause_clock_as_the_woven_background() {
        let mut motion = Motion::default();
        motion.move_pointer(100.0, 100.0, 1000.0, 500.0, 0.0); motion.press_pointer(0.0);
        motion.toggle(0.2);
        let pose = motion.pointer.sample(motion.pointer_time(0.2));
        assert_eq!(motion.pointer.sample(motion.pointer_time(50.0)), pose);
        motion.release_pointer(50.0);
        assert_eq!(motion.pointer.sample(motion.pointer_time(50.0)), pose);
        motion.toggle(100.0);
        assert_eq!(motion.pointer.sample(motion.pointer_time(100.0)), pose);
        assert!(motion.pointer.sample(motion.pointer_time(100.3))[2] < pose[2]);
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
    #[test] #[ignore]
    fn startup_pointer_previews() {
        let directory = std::env::var("THREADDECK_LOADING_SNAPSHOT").expect("set a snapshot output directory");
        std::fs::create_dir_all(&directory).unwrap();
        for (name, held) in [("center", None), ("hover", Some(false)), ("hold", Some(true))] {
            let script = format!("{directory}/{name}-input.json");
            let mut events = vec![];
            if let Some(held) = held {
                events.push(serde_json::json!({"t":0.1,"type":"move","x":1100,"y":320}));
                if held { events.push(serde_json::json!({"t":0.2,"type":"down","x":1100,"y":320})); }
            }
            std::fs::write(&script, serde_json::to_vec(&serde_json::json!({"events":events})).unwrap()).unwrap();
            let mut spec = AppSpec::new("Startup pointer parity", (1440.0, 940.0), || fixture(true), crate::ui::view);
            spec.fonts = &[include_bytes!("../../../public/fonts/JetBrainsMono-Regular.woff2")]; spec.families = ("JetBrains Mono", "JetBrains Mono");
            App::new(spec).srgb_blend(true).args(vec!["--snap".into(), format!("{directory}/{name}.png"), "--script".into(), script, "--scale".into(), "1".into(), "--at".into(), "0.5".into(), "--fps".into(), "10".into()]).run();
        }
        // The clock, palette and startup status are identical in all three runs.
        // A broken WGSL pipeline falls back successfully, but produces identical PNGs.
        let image = |name| std::fs::read(format!("{directory}/{name}.png")).unwrap();
        assert!(image("center") != image("hover"), "pointer motion must visibly distort the shader, not render its plain fallback");
        assert!(image("hover") != image("hold"), "holding must visibly strengthen the distortion");
    }
}
