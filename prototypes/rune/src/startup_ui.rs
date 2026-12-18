//! Electron startup.html/startup.css drafting-frame layout, in native Rune.
//! Three real supervisor tasks, not a fabricated fourth summary operation.
use crate::{State, startup::{Phase, Status}};
use rune::{Align, Beat, Color, El, ElementShader, Icon, ScrollSpec, Sequence, TextStyle, Tx, col, el, row, text};

fn font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.6) }
fn copy(value: impl Into<String>, size: f32, color: Color) -> El { text(value).font(font(size)).color(color).w_full().wrap() }
fn action(s: &State, key: &str, label: &str, callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    el().key(key).role("button").label(label).focusable(true).min_h(32.0).px(10.0).center().radius(6.0)
        .border(1.0, t.rule).fill(t.surface).hover_fill(t.hover).focus_ring(2.0, 3.0, t.accent)
        .child(text(label).font(font(10.0)).color(t.ink)).on_press(callback)
}
fn brand(s: &State, reduced: bool) -> El {
    let t = s.preferences.theme();
    const MARK: Icon = Icon { name: "startup-brand", view: 32.0, body: r#"<g transform="translate(4 4)" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="m12 3 9 5-9 5-9-5 9-5Z M3 12l9 5 9-5 M3 16l9 5 9-5"/></g>"# };
    let (animate, offset) = s.startup_loom.timing(reduced, s.window_visible, 0.0);
    let mark = rune::icon(&MARK, 62.0).color(t.accent)
        .shader(ElementShader::new(include_str!("loading/startup-mark.wgsl")).clock(animate)
            .uniform_f32(offset).uniform_f32(if reduced { 1.0 } else { 0.0 }));
    el().key("startup-brand").size(90.0, 90.0).a11y_hidden().fill(t.ground)
        .child(el().absolute(44.5, -24.0).w(1.0).h(138.0).fill(t.rule))
        .child(el().absolute(-24.0, 44.5).w(138.0).h(1.0).fill(t.rule))
        .child(el().size(70.0, 70.0).absolute(10.0, 10.0).fill(t.ground).center().child(mark))
}
fn hatch(color: Color, width: f32) -> El {
    let mut out = el().w(width).h_full().clip_rounded(0.0).a11y_hidden();
    // Fixed-pitch CSS hatch, clipped to the row. Supports wrapped status details.
    for i in -3..64 { out = out.child(el().absolute(-width, i as f32 * 8.485).w(width * 3.0).h(1.0).rotate(-std::f32::consts::FRAC_PI_4).fill(color)); }
    out
}
fn stage(s: &State, index: usize, name: &str, detail: &str, phase: Phase, animate: bool) -> El {
    let t = s.preferences.theme();
    let glyph = match phase {
        Phase::Pending => text("·").font(font(12.0)).color(t.subtle),
        Phase::Ready => text("✓").font(font(12.0)).color(t.working),
        Phase::Working => {
            let spinner = el().size(15.0, 15.0).radius(7.5).border(1.0, t.rule)
                .border_sides([1.0, 0.0, 0.0, 0.0], t.accent);
            const SPIN: &[Beat] = &[Beat::new(0.0), Beat::new(1.0).rotate(std::f32::consts::TAU).easing(rune::Easing::LINEAR)];
            if animate { spinner.sequence(Sequence::new(SPIN).repeating()) } else { spinner }
        },
    };
    el().key(format!("startup-stage-{index}")).role("listitem").label(format!("{name}: {}. {detail}", phase.label())).w_full().min_h(78.0)
        .fill(if phase == Phase::Working { crate::appearance::mix(t.accent, t.ground, 0.045) } else { t.ground })
        .border_sides([0.0, 0.0, if index < 2 { 1.0 } else { 0.0 }, 0.0], t.rule)
        .child(hatch(t.subtle.alpha(0.17), 14.0).absolute(0.0, 0.0).border_sides([0.0, 1.0, 0.0, 0.0], t.rule))
        .child(row().w_full().pl(14.0).pr(14.0).center_y()
            .child(col().grow(1.0).min_w(0.0).px(13.0).py(14.0).gap(4.0)
                .child(copy(name, 12.0, t.text).font(TextStyle::new(12.0, 500.0).lh(19.2)))
                .child(copy(detail, 11.0, t.muted)))
            .child(el().w(33.0).center().child(glyph.a11y_hidden())))
        .child(hatch(t.subtle.alpha(0.17), 14.0).pin(None, Some(0.0), Some(0.0), Some(0.0)).border_sides([0.0, 0.0, 0.0, 1.0], t.rule))
}
fn corners(color: Color) -> El {
    let mut out = el().absolute(-6.0, -6.0).w_full().h_full().a11y_hidden();
    for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
        out = out.child(el().size(12.0, 12.0).pin(if right { None } else { Some(0.0) }, if bottom { None } else { Some(0.0) }, if right { Some(-12.0) } else { None }, if bottom { Some(-12.0) } else { None })
            .border_sides([if bottom { 0.0 } else { 1.0 }, if right { 1.0 } else { 0.0 }, if bottom { 1.0 } else { 0.0 }, if right { 0.0 } else { 1.0 }], color));
    }
    out
}
pub fn view(s: &State, status: &Status, reduced: bool) -> El {
    let t = s.preferences.theme(); let error = status.error.is_some();
    let animate = !reduced && s.window_visible && !s.startup_loom.paused();
    let count = status.phases.iter().filter(|phase| **phase == Phase::Ready).count();
    let identity = col().key("startup-identity").w_full().items_center()
        .child(brand(s, reduced).mb(24.0))
        .child(text("YOUR AGENT SWITCHBOARD").font(font(10.0).tracking(1.5)).color(t.muted).mb(7.0))
        .child(text("ThreadDeck").font(TextStyle::new(32.0, 600.0).lh(41.6).tracking(-1.4)).color(t.text))
        .child(text(if error { "Your workspace could not start." } else { "Getting your workspace ready." }).font(font(12.0)).color(t.muted).mt(13.0));
    let heading = row().w_full().gap(8.0).center_y().mb(12.0)
        .child(text("STARTUP SEQUENCE").font(font(11.0).tracking(0.7)).color(t.muted).grow(1.0))
        .child(text(format!("{count:02} / 03 COMPLETE")).key("startup-ready-count").role("status").label(format!("{count} of 3 startup tasks complete")).font(font(11.0).tracking(0.7)).color(t.muted));
    let mut stages = col().key("startup-stages").role("list").label("Startup progress").w_full().border(1.0, t.rule).fill(t.ground);
    for (index, name) in ["Windows Subsystem for Linux", "Dashboard backend", "Kimaki"].into_iter().enumerate() {
        stages = stages.child(stage(s, index, name, &status.stages[index], status.phases[index], animate));
    }
    let stages = el().w_full().child(stages).child(corners(t.subtle));
    let mut content = col().key("startup-content").w_full().px(36.0).py(48.0)
        .child(identity.mb(43.0)).child(heading).child(stages)
        .child(el().w_full().h(4.0).mt(26.0).clip_rounded(0.0).child(hatch(t.subtle.alpha(0.17), 358.0)))
        .child(copy(if error { "Startup paused. Your existing services are safe." } else { "Your workspace will open automatically." }, 11.0, t.muted).key("startup-status").role("status").align(Align::Center).mt(19.0));
    if let Some(error) = &status.error {
        content = content.child(col().key("startup-error").w_full().padding(14.0).mt(22.0).gap(14.0).radius(10.0).fill(t.danger.alpha(0.03)).border(1.0, t.danger.alpha(0.15))
            .child(copy(error, 12.0, t.danger).role("alert"))
            .child(action(s, "retry-desktop-startup", "Retry startup", |s, _| s.startup.retry()).disabled(!s.startup.can_retry())));
    }
    let mut utilities = row().w_full().gap(8.0).justify_center().mt(16.0)
        .child(action(s, "open-startup-log", "Open startup log", |s, tx| { if let Err(error) = tx.open_path(&s.startup.log) { s.shell.error = Some(format!("Could not open startup log: {error}")); } }));
    if !reduced { utilities = utilities.child(action(s, "startup-loom-pause", if s.startup_loom.paused() { "Resume animation" } else { "Pause animation" }, |s, tx| s.startup_loom.toggle(tx.t()))); }
    content = content.child(utilities);
    if let Some(error) = &s.shell.error { content = content.child(copy(error, 12.0, t.danger).role("alert").mt(12.0)); }
    let footer = copy("LOCAL · YOUR SESSIONS STAY ON YOUR MACHINE", 10.0, t.muted).key("startup-privacy").font(font(10.0).tracking(0.3)).align(Align::Center).px(14.0).py(18.0);
    let surface = el().key("desktop-startup").role("region").label("ThreadDeck startup").w_full().h_full().fill(t.ground)
        .child(crate::loading_loom::background(s, true, reduced))
        .child(el().w_full().h_full().center().child(col().key("startup-shell").w_full().max_w(430.0).h_full()
            .child(el().key("startup-plane").pin(Some(22.0), Some(34.0), Some(22.0), Some(80.0)).fill(t.ground).a11y_hidden()
                .shader(ElementShader::new(include_str!("loading/startup-plane.wgsl")).uniform_color(t.accent).uniform_color(t.text)))
            .child(el().key("startup-scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default())
                .child(el().w_full().h_full().min_h(760.0).center().child(content)))
            .child(footer)));
    crate::loading_loom::startup_input(surface, reduced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};
    fn runtime(status: Status, size: (f32, f32), reduced: bool) -> Runtime<State> {
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;s.preferences=Default::default();
        s.startup=crate::startup::fixture_status(status);
        let mut rt=Runtime::new(s,crate::ui::view,size,Env::new(true,1.0));
        rt.set_system_reduced_motion(reduced);for _ in 0..3 {rt.frame(0.016);}rt
    }
    #[test] fn drafting_frame_is_centered_with_source_width_and_row_measurements() {
        let rt=runtime(Status::default(),(1440.0,940.0),true);
        let shell=rt.presented("startup-shell").unwrap().0;
        assert_eq!(shell[0],505.0);assert_eq!(shell[2],430.0);
        let stages=rt.presented("startup-stages").unwrap().0;
        assert_eq!(stages[0],541.0);assert_eq!(stages[2],358.0);
        let brand=rt.presented("startup-brand").unwrap().0;
        assert_eq!(brand[2],90.0);assert_eq!(brand[3],90.0);
        assert_eq!(brand[0]+45.0,720.0);
        for index in 0..3 {assert!(rt.presented(&format!("startup-stage-{index}")).unwrap().0[3]>=78.0);}
        assert!(rt.find("startup-stage-3").is_none(),"no fabricated summary task");
    }
    #[test] fn errors_and_short_windows_keep_log_retry_and_privacy_available() {
        let mut status=Status::default();status.error=Some("Could not reach the dashboard. Check the log and retry.".into());
        let rt=runtime(status,(1080.0,680.0),true);
        for key in ["startup-scroll","startup-error","retry-desktop-startup","open-startup-log","startup-privacy"] {assert!(rt.find(key).is_some(),"{key}");}
        let shell=rt.presented("startup-shell").unwrap().0;
        assert_eq!(shell[0]+shell[2]/2.0,540.0);
        let footer=rt.presented("startup-privacy").unwrap().0;
        assert!(footer[1]+footer[3]<=680.0);
        assert!(rt.state.composer.outgoing.is_empty());assert!(!rt.state.startup.status().ready);
    }
    #[test] fn completed_tasks_wait_for_real_readiness_then_remove_the_startup_surface() {
        let status=Status {phases:[Phase::Ready;3],..Default::default()};
        let mut rt=runtime(status,(1440.0,940.0),true);
        assert!(rt.find("desktop-startup").is_some());
        rt.state.startup=crate::startup::fixture_status(Status {ready:true,phases:[Phase::Ready;3],..Default::default()});
        assert!(crate::startup::view(&rt.state,true).is_none());
    }
}
