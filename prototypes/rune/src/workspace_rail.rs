//! Production rail order and hover affordances. This module is presentation only;
//! navigation and all reviewed backend operations keep their existing handlers.
use crate::{State, appearance::{self, Mode}, shell::{self, Popup}};
use rune::{Anim, Cursor, Cx, Curve, Easing, El, HelpLook, Icon, ScrollSpec, Side, TextStyle, Tx, col, el, row, text};

#[derive(Default)]
pub struct Rail { pub open: bool, pub settings_bottom: Option<f32> }
pub fn modal_open(s: &State)->bool {s.shell.rail.open && crate::responsive::mobile(s)}

fn dismiss(s: &mut State, tx: &mut Tx) {
    s.shell.rail.open = false;
    tx.focus("workspace-menu", true);
}
pub fn close_button(s: &State, key: &str, label: &str, close: fn(&mut State, &mut Tx)) -> El {
    let t = s.preferences.theme();
    el().key(key).role("button").label(label).help(label).focusable(true).cursor(Cursor::Pointer)
        .size(44.0, 44.0).min_h(44.0).min_w(44.0).center().radius(8.0).hover_fill(t.row)
        .focus_ring(2.0, 2.0, t.accent).child(shell::icon(s, "X", 20.0, t.ink)).on_press(close)
}
pub fn header(s: &State) -> El {
    let t = s.preferences.theme();
    let mut menu = col().size(44.0, 44.0).center().gap(4.0).radius(8.0).hover_fill(t.row)
        .key("workspace-menu").role("button").label("Open workspace navigation").help("Open workspace navigation").help_side(Side::Bottom).cursor(Cursor::Pointer)
        .focusable(true).focus_ring(2.0, 2.0, t.accent).expanded(modal_open(s)).controls("workspace-drawer")
        .on_press(|s: &mut State, tx: &mut Tx| { s.shell.rail.open = true; tx.focus("workspace-close", true); });
    for _ in 0..3 { menu = menu.child(el().size(18.0, 2.0).fill(t.muted)); }
    row().w_full().h(52.0).min_h(52.0).center_y().gap(10.0).px(7.0).child(menu)
        .child(shell::icon(s, "Brand", 21.0, t.ink)).child(text("ThreadDeck").font(TextStyle::new(14.0, 500.0)).color(t.text))
}

fn motion(animated: bool) -> Anim {
    if animated { Curve::tween(0.15, Easing::cubic(0.4, 0.0, 0.2, 1.0)).into() } else { Anim::INSTANT }
}
pub(super) fn symbol(name: &str, color: rune::Color, animated: bool) -> El {
    macro_rules! glyph { ($name:literal) => { &Icon { name: concat!("rail-", $name), view: 24.0, body: include_str!(concat!("../assets/rail/", $name, ".svg")) } }; }
    let icon: &'static Icon = match name {
        "AudioLines" => glyph!("AudioLines"),
        "MessagesSquare" => glyph!("MessagesSquare"), "CalendarDays" => glyph!("CalendarDays"), "Lightbulb" => glyph!("Lightbulb"),
        "CalendarRange" => glyph!("CalendarRange"), "Puzzle" => glyph!("Puzzle"), "Sun" => glyph!("Sun"), "Moon" => glyph!("Moon"),
        "Settings" => glyph!("Settings"), "Newspaper" => glyph!("Newspaper"), "Monitor" => glyph!("Monitor"), _ => glyph!("SidebarToggle"),
    };
    rune::icon(icon, 20.0).color(color).group_motion(motion(animated), motion(animated)).a11y_hidden()
}
fn button(s: &State, key: &str, name: &str, label: &str, selected: bool, animated: bool, callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let document = matches!(key, "rail-threads" | "rail-schedules" | "rail-proposals" | "rail-calendar" | "rail-moonlight" | "rail-plugins");
    let callback = move |s: &mut State, tx: &mut Tx| {
        if document { s.project_browser.open = false; }
        callback(s, tx);
    };
    let t = s.preferences.theme();
    // Electron's pressed section retains its accent through hover and focus.
    let fill = if selected { appearance::mix(t.accent, t.surface, 0.12) } else { t.surface };
    let hover = if selected { fill } else { t.row };
    if modal_open(s) {
        let ink = if selected { t.ink } else { t.muted };
        let icon = match name {
            "Hush" => shell::icon(s, name, 23.0, ink), "Profile" => shell::avatar(s, 30.0),
            _ => symbol(name, ink, animated),
        };
        let navigate = !matches!(key, "theme-toggle" | "settings-trigger" | "profile-trigger");
        return row().key(key).role("button").label(label).help(label).focusable(true).cursor(Cursor::Pointer)
            .w_full().h(48.0).min_h(48.0).px(12.0).gap(12.0).center_y().radius(8.0)
            .fill(fill).hover_fill(hover).focus_ring(2.0, 2.0, t.accent).child(icon)
            .child(text(label).font(TextStyle::new(12.0, 400.0)).color(ink).unselectable())
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if navigate { dismiss(s, tx); }
                callback(s, tx);
            });
    }
    el().key(key).role("button").label(label).help(label).help_side(Side::Right).help_delay(0.35).focusable(true)
        .size(36.0, 36.0).min_h(36.0).radius(8.0).center().hover_group()
        .fill(fill).hover_fill(hover).focus_fill(hover).hover_motion(motion(animated), motion(animated))
        .focus_ring(2.0, 2.0, t.accent).frame_motion(Anim::INSTANT)
        .child({
            let ink = if selected { t.ink } else { t.muted };
            if name == "Hush" { shell::icon(s, name, 23.0, ink) }
            else { symbol(name, ink, animated).group_color(if selected { ink } else { t.text }) }
        })
        .on_press(callback)
}
/// One provider for the workspace, like Electron. Rail triggers explicitly use
/// Side::Right; the rest default to Top, regardless of where focus was last.
pub fn configure_help(s: &State, cx: &mut Cx<State>) {
    let dark = s.preferences.mode == Mode::Dark;
    let t = s.preferences.theme();
    let look = HelpLook::system(dark).fill(t.surface).ink(t.text).ring(1.0, t.rule).radius(6.0)
            // Chromium rounds this mono face to a 7px advance at 11px; Rune's
            // unhinted advance is 6.6px. Match the measured glyph positions.
            .padding(13.0, 9.0).font(TextStyle::new(11.0, 400.0).lh(18.7).tracking(0.4)).max_width(Some(360.0))
            .side(Side::Top).gap(6.0).arrow(5.0).margin(12.0).delay(0.35).skip_delay(0.3).on_focus(true)
            .keycaps(t.surface,t.subtle,TextStyle::new(9.0,400.0),false).keycap_shape(16.0,4.0,4.0,4.0,4.0)
            // Measured production tooltips pop after the delay: no opacity,
            // scale or slide animation is authored (getAnimations() is empty).
            .fade(0.0, 0.0, 1.0)
            .shadows([rune::Shadow {x:0.0,y:8.0,blur:24.0,color:rune::Color::BLACK.alpha(0.2),..Default::default()}]);
    cx.help_look(look);
}
pub fn view(s: &State, viewport: (f32, f32)) -> El {
    let t = s.preferences.theme(); let small = viewport.0 <= 760.0; let short = viewport.1 <= 650.0;
    let gap = if short { 8.0 } else if small { 16.0 } else { 20.0 };
    let voice = crate::voice_call::enabled(s);
    let group_gap = if short || small || (voice && viewport.1 < 800.0) { 4.0 } else { 14.0 };
    let mut sections = col().key("rail-sections").role("group").label("Workspace sections").gap(group_gap).pt(15.0).min_w(36.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.rule)
        .child(button(s, "rail-threads", "MessagesSquare", "Threads", s.conversation_visible(), false, |s, tx| {
            s.moonlight = None;
            s.schedules.visible = false; s.proposals.visible = false; s.plugins.visible = false;
            crate::retention::close(s, tx);
            crate::catch_up::leave(s, tx); s.finder.clear();
            if !crate::responsive::narrow(s) { s.preferences.sidebar_hidden = false; s.save_preferences(); }
            crate::responsive::reveal(s,tx);
        }))
        .child(button(s, "rail-schedules", "CalendarDays", "Schedules", s.schedules.visible, false, |s, tx| { s.finder.clear(); crate::schedules::open(s, tx);crate::responsive::reveal(s,tx); }))
        .child(button(s, "rail-proposals", "Lightbulb", "Proposals", s.proposals.visible, false, |s, tx| { s.finder.clear(); crate::proposals::open(s, tx);crate::responsive::reveal(s,tx); }));
    if crate::calendar::allowed(s) {
        sections = sections.child(button(s, "rail-calendar", "CalendarRange", "Calendar", s.plugins.visible && s.plugins.calendar_view.visible, false, |s, tx| { s.finder.clear(); crate::plugins::open(s, tx); crate::calendar::open(s, tx); }));
    }
    if voice {
        let active = s.voice_call.active();
        let label = if active { "End voice call · Ctrl+Shift+Space" } else { "Voice Assistant · Ctrl+Shift+Space" };
        sections = sections.child(button(s, "rail-voice", "AudioLines", label, active, false, crate::voice_call::toggle));
    }
    sections = sections.child(button(s, "rail-moonlight", "Hush", "Scenes", s.moonlight.is_some(), false, crate::moonlight::toggle)
        .expanded(s.moonlight.is_some()).controls("moonlight-workspace"));
    const RAIL_AVATAR: f32 = 30.0;
    let profile = if small {
        button(s, "profile-trigger", "Profile", "Profile and preferences", false, false, |s, tx| shell::toggle_popup(s, Popup::Profile, tx))
    } else { el().key("profile-trigger").role("button").label("Profile and preferences").help("Profile and preferences").help_side(Side::Right).help_delay(0.35).focusable(true)
        .expanded(s.shell.popup == Some(Popup::Profile)).controls("dock-popup").size(36.0, 36.0).min_h(36.0).padding(3.0).radius(18.0)
        .hover_fill(t.row).focus_fill(t.row).hover_motion(Anim::INSTANT, Anim::INSTANT).focus_ring(2.0, 2.0, t.accent).child(shell::avatar(s, RAIL_AVATAR))
        .on_press(|s: &mut State, tx: &mut Tx| shell::toggle_popup(s, Popup::Profile, tx)) }
        .on_drawn_layout(|s:&mut State,rect|s.profile_popup.anchor=Some(rect));
    let rail = col().key("workspace-rail").role("navigation").label("Workspace controls").h_full().fill(t.surface).scroll(ScrollSpec::default());
    let rail = if small {
        let count = crate::catch_up::unseen(s);
        let review = if count == 0 { "Review summary".to_owned() } else { format!("Review summary ({count})") };
        rail.w_full().px(16.0).py(12.0).gap(8.0)
            .child(row().w_full().center_y().min_h(56.0).gap(10.0).pb(12.0).border_sides([0.0,0.0,1.0,0.0],t.rule)
                .child(shell::icon(s,"Brand",23.0,t.ink))
                .child(text("Workspace").font(TextStyle::new(15.0,500.0)).color(t.text).grow(1.0))
                .child(close_button(s,"workspace-close","Close workspace navigation",dismiss)))
            .child(button(s,"sidebar-toggle","SidebarToggle","Thread browser",false,false,crate::responsive::reveal))
            .child(button(s,"catch-up-trigger","Newspaper",&review,s.catch_up.visible,false,crate::catch_up::open))
            .child(sections.w_full().pb(12.0))
    } else { rail.w(64.0).px(11.0)
        .pt(if short { 11.0 } else if small { 19.0 } else { 23.0 }).pb(if short { 11.0 } else if small { 15.0 } else { 19.0 }).gap(gap)
        .border(1.0, t.rule).radius(14.0).items_center()
        .child(el().key("rail-brand").role("img").label("ThreadDeck").help("ThreadDeck").help_side(Side::Right).help_delay(0.35).size(32.0,32.0).min_h(32.0).center()
            .child(shell::icon(s,"Ready",RAIL_AVATAR,t.ink).key("rail-hush-avatar")))
        .child(button(s, "sidebar-toggle", "SidebarToggle", "Toggle session sidebar", false, false, crate::responsive::toggle)
            .help(if if crate::responsive::narrow(s){!crate::responsive::is_open(s)}else{s.preferences.sidebar_hidden} { "Open sidebar" } else { "Collapse sidebar" }).expanded(if crate::responsive::narrow(s){crate::responsive::is_open(s)}else{!s.preferences.sidebar_hidden}).controls("thread-sidebar"))
        .child(crate::catch_up::trigger(s))
        .child(sections) };
    let bottom = col().key("rail-bottom").gap(group_gap);
    let bottom = if small { bottom.w_full() } else { bottom.items_center() };
    rail
        // The spacer implements margin-top:auto, not an extra rail gap.
        .child(el().grow(1.0).min_h(0.0).mt(-gap))
        .child(bottom
            .child(button(s, "rail-plugins", "Puzzle", "Plugins", s.plugins.visible && !s.plugins.calendar_view.visible, false, |s, tx| { s.finder.clear(); crate::plugins::open(s, tx); }))
            .child(button(s, "theme-toggle", if s.preferences.mode == Mode::Dark { "Sun" } else { "Moon" }, if s.preferences.mode == Mode::Dark { "Switch to light mode" } else { "Switch to dark mode" }, false, true, |s, _| {
                s.preferences.mode = if s.preferences.mode == Mode::Dark { Mode::Light } else { Mode::Dark }; s.save_preferences();
            }))
            .child(button(s, "settings-trigger", "Settings", "App controls", false, true, |s, tx| shell::toggle_popup(s, Popup::Interface, tx))
                .help("Settings").expanded(matches!(s.shell.popup, Some(Popup::Interface | Popup::Storage))).controls("dock-popup")
                .on_drawn_layout(|s: &mut State, [_, y, _, h]| s.shell.rail.settings_bottom = Some(y + h)))
            .child(button(s,"rail-preview","Monitor","Open local app preview",false,false,crate::local_preview::open)
                .help("Local app preview (experimental)"))
            .child(profile))
}
pub fn overlay(s: &State) -> El {
    if !modal_open(s) { return el(); }
    let size = (s.responsive.width, s.responsive.height);
    let width = (size.0 - 44.0).clamp(0.0, 310.0);
    let fade = Curve::tween(0.3, Easing::cubic(0.25, 0.1, 0.25, 1.0));
    el().key("workspace-drawer").role("dialog").label("Workspace").absolute(0.0,0.0).w_full().h_full()
        .focus_return("workspace-menu").modal_tx(true, dismiss)
        .child(el().absolute(0.0,0.0).w_full().h_full().fill(rune::Color::BLACK.alpha(8.0/15.0))
            .transition(rune::Transition::opacity()).transition_motion(fade,fade).on_press(dismiss))
        .child(crate::responsive::slide(el().key("workspace-panel").absolute(0.0,0.0).w(width).h_full()
            .on_press(|_: &mut State| {}).child(view(s, size)), width))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn runtime(light:bool,calendar:bool,size:(f32,f32))->rune::Runtime<State> {
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;
        s.preferences=appearance::Preferences {mode:if light {Mode::Light}else{Mode::Dark},dark:appearance::Dark::Charcoal,..Default::default()};
        if calendar {s.plugins.data=Some(crate::plugins::decode(serde_json::json!({"plugins":[{"id":"calendar","enabled":true,"available":true,"reason":null,"timezone":"UTC"}]})).unwrap());}
        let mut rt=rune::Runtime::new(s,|s,cx|{configure_help(s,cx);rune::row().w_full().h_full().child(view(s,cx.window_size())).child(el().key("outside").help("Outside help").grow(1.0).h_full())},size,rune::Env::new(!light,1.0));rt.frame(0.0);rt
    }
    fn hover(rt:&mut rune::Runtime<State>,key:&str) {let(x,y)=rt.find(key).unwrap();rt.pointer_move(x,y);rt.frame(0.0);}
    #[test] fn rail_matches_electron_order_and_geometry() {
        let rt=runtime(false,true,(1440.0,878.0));
        assert_eq!(rt.presented("rail-hush-avatar").unwrap().0,[17.0,24.0,30.0,30.0]);
        for(key,y)in[("sidebar-toggle",75.0),("catch-up-trigger",131.0),("rail-threads",202.0),("rail-schedules",252.0),("rail-proposals",302.0),("rail-calendar",352.0),("rail-plugins",623.0),("theme-toggle",673.0),("settings-trigger",723.0),("rail-preview",773.0),("profile-trigger",823.0)]{
            assert_eq!(rt.presented(key).unwrap().0,[14.0,y,36.0,36.0],"{key}");
        }
        assert_eq!(rt.presented("rail-moonlight").unwrap().0,[14.0,402.0,36.0,36.0]);
        assert!(rt.find("rail-search").is_none());assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn optional_calendar_does_not_leave_an_empty_rail_slot() {
        let rt=runtime(false,false,(1440.0,878.0));assert!(rt.find("rail-calendar").is_none());
        assert_eq!(rt.presented("rail-moonlight").unwrap().0[1],352.0);
        assert_eq!(rt.presented("rail-sections").unwrap().0[3],201.0);assert_eq!(rt.presented("rail-plugins").unwrap().0[1],623.0);
    }
    #[test] fn tooltips_wait_then_use_right_hand_source_surface_and_skip_delay() {
        for light in[false,true] {
            let mut rt=runtime(light,true,(1440.0,878.0));hover(&mut rt,"rail-schedules");
            rt.frame(0.34);assert!(rt.help_tooltip().is_none());rt.frame(0.02);
            let(text,rect)=rt.help_tooltip().expect("tooltip after 350ms");assert_eq!(text,"Schedules");assert!((rect[0]-61.0).abs()<1.0);assert!((rect[3]-36.7).abs()<1.0,"{rect:?}");
            hover(&mut rt,"rail-proposals");assert_eq!(rt.help_tooltip().map(|(text,_)|text),Some("Proposals"));
            rt.key(rune::KeyEvent::from(rune::Key::Escape));rt.frame(0.0);assert!(rt.help_tooltip().is_none());
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test] fn keyboard_focus_reveals_help_without_waiting() {
        let mut rt=runtime(false,true,(1440.0,878.0));rt.pointer_move(1.0,500.0);
        rt.key(rune::KeyEvent::from(rune::Key::Tab));rt.frame(0.0);rt.frame(0.0);
        assert_eq!(rt.help_tooltip().map(|(text,_)|text),Some("Collapse sidebar"));
    }
    #[test] fn short_windows_keep_fixed_targets_and_scroll_to_bottom_controls() {
        let rt=runtime(false,true,(1440.0,600.0));
        for key in["sidebar-toggle","catch-up-trigger","rail-threads","rail-plugins","profile-trigger"]{assert_eq!(rt.presented(key).unwrap().0[3],36.0);}
        assert_eq!(rt.presented("sidebar-toggle").unwrap().0[1],51.0);
    }
    #[test] fn reduced_motion_keeps_the_measured_tooltip_delay_without_added_fades() {
        let mut rt=runtime(false,true,(1440.0,878.0));rt.set_system_reduced_motion(true);hover(&mut rt,"rail-schedules");
        rt.frame(0.34);assert!(rt.help_tooltip().is_none());rt.frame(0.02);
        assert_eq!(rt.help_tooltip().map(|(text,_)|text),Some("Schedules"));
    }
    #[test] fn crossing_from_rail_to_sidebar_keeps_warm_help_and_changes_anchor_side() {
        for light in [false, true] {
            let mut s=crate::initial(); s.demo=true; s.replay_mode=false;
            s.preferences=appearance::Preferences {mode:if light {Mode::Light}else{Mode::Dark},..Default::default()};
            let mut rt = rune::Runtime::new(s, crate::ui::view, (1440.0,940.0), rune::Env::new(!light,1.0));
            rt.frame(0.0);
            hover(&mut rt,"rail-schedules"); rt.frame(0.36);
            assert_eq!(rt.help_tooltip().unwrap().0, "Schedules");
            hover(&mut rt,"thread-options");
            let (label, rect) = rt.help_tooltip().unwrap();
            assert_eq!(label,"Thread options");
            let anchor = rt.presented("thread-options").unwrap().0;
            assert!((rect[1] + rect[3] < anchor[1] || rect[1] > anchor[1] + anchor[3]) && (rect[3]-36.7).abs() < 1.0);
            rt.key(rune::KeyEvent::from(rune::Key::Escape)); rt.frame(0.0);
            assert!(rt.help_tooltip().is_none());
        }
    }
    #[test] fn warm_traversal_survives_a_brief_trip_outside_the_rail() {
        let mut rt=runtime(false,true,(1440.0,878.0));hover(&mut rt,"rail-schedules");rt.frame(0.36);
        rt.pointer_move(200.0,500.0);rt.frame(0.0);rt.frame(0.1);hover(&mut rt,"rail-proposals");
        assert_eq!(rt.help_tooltip().map(|(text,_)|text),Some("Proposals"));
    }
    #[test] fn synthetic_preview_never_launches_a_browser_or_sends() {
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;
        crate::local_preview::open(&mut s,&mut rune::Tx::default());
        assert!(s.local_preview.is_none());assert!(s.composer.outgoing.is_empty());
    }
}
