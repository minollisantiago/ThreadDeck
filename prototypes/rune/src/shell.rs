//! Native version of the rounded Electron rail, grouped thread browser and dock menus.
use crate::{State, appearance::{self, Filter, Mode}, finder, open_thread};
use rune::{Align, El, Image, ImageCache, ScrollSpec, Side, TextStyle, Tx, col, el, row, text};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Copy, PartialEq)]
pub enum Popup { Interface, Profile, Threads, Schedules, Proposals, Shortcuts, Desktop, Storage }
pub struct Shell {
    pub popup: Option<Popup>, pub error: Option<String>, icons: HashMap<&'static str, Image>, pub cache: Option<ImageCache>,
    pub rail: crate::workspace_rail::Rail,
    pub sidebar_resizing: bool,
}
impl Shell {
    pub fn new(error: Option<String>) -> Self { Self { popup: None, error, icons: HashMap::new(), cache: None, rail: Default::default(), sidebar_resizing:false } }
    pub fn load_icons(&mut self, waker: Arc<dyn Fn() + Send + Sync>) {
        let cache = ImageCache::new(waker);
        macro_rules! icon { ($name:literal) => { self.icons.insert($name, cache.load(include_bytes!(concat!("../assets/icons/", $name, ".png")) as &[u8])); }; }
        self.icons.insert("Brand", cache.load(include_bytes!("../../../electron/brand.png") as &[u8]));
        icon!("PanelLeft"); icon!("MessagesSquare"); icon!("Search"); icon!("SearchCode");
        icon!("Sun"); icon!("Moon"); icon!("Settings"); icon!("UserRound"); icon!("RefreshCw");
        icon!("ChevronDown"); icon!("ChevronRight"); icon!("Hash"); icon!("Ellipsis"); icon!("X"); icon!("Keyboard"); icon!("ExternalLink");
        icon!("Link"); icon!("Check");
        self.icons.insert("Ready", cache.load(include_bytes!("../../../src/assets/hush/ready.png") as &[u8]));
        self.icons.insert("Thinking", cache.load(include_bytes!("../../../src/assets/hush/thinking.png") as &[u8]));
        self.icons.insert("Reading", cache.load(include_bytes!("../../../src/assets/hush/reading.png") as &[u8]));
        self.icons.insert("Asleep", cache.load(include_bytes!("../../../src/assets/hush/asleep.png") as &[u8]));
        icon!("Copy");
        icon!("Paperclip"); icon!("ArrowUp"); icon!("ListPlus");
        icon!("Expand"); icon!("Minimize2");
        icon!("Newspaper");
        icon!("Pin");
        icon!("AppWindow");
        icon!("ArrowLeft"); icon!("ArrowRight"); icon!("Folder"); icon!("Pencil");
        icon!("Clock3");
        icon!("Lightbulb");
        icon!("Puzzle");
        icon!("Mic"); icon!("Play"); icon!("Trash2");
        icon!("Plus"); icon!("FolderPlus"); icon!("ChevronsDownUp"); icon!("ChevronsUpDown"); icon!("CheckCheck"); icon!("Group"); icon!("CircleAlert"); icon!("Repeat2");
        icon!("Inbox"); icon!("CircleDashed"); icon!("CircleCheck"); icon!("CircleX");
        icon!("CalendarDays");
        icon!("FileCode2"); icon!("ShieldCheck"); icon!("ArrowUpRight"); icon!("MessageSquare");
        icon!("CalendarRange"); icon!("ChevronLeft"); icon!("SlidersHorizontal");
        icon!("Layers"); icon!("GitCompareArrows"); icon!("FlaskConical");
        self.cache = Some(cache);
    }
}
fn font(size: f32) -> TextStyle { TextStyle::new(size, 500.0).lh(size * 1.55) }
pub fn icon(s: &State, name: &str, size: f32, tint: rune::Color) -> El {
    if name == "EllipsisVertical" {
        return rune::icon(&rune::Icon { name: "EllipsisVertical", view: 24.0, body: r#"<g fill="currentColor"><circle cx="12" cy="5" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="12" cy="19" r="2"/></g>"# }, size).color(tint).a11y_hidden();
    }
    if name == "Archive" {
        return rune::icon(&rune::Icon { name: "Archive", view: 24.0, body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3" width="20" height="5" rx="1"/><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8M10 12h4"/></g>"# }, size).color(tint).a11y_hidden();
    }
    let base = el().size(size, size).a11y_hidden();
    let name = if name == "Hush" { "Brand" } else { name };
    let Some(image) = s.shell.icons.get(name) else { return base; };
    let icon = base.pixels(image.pixels());
    match name {
        "Brand" | "Ready" | "Thinking" | "Reading" | "Asleep" => icon,
        _ => icon.pixels_tint(tint),
    }
}
fn icon_button(s: &State, key: &str, label: &str, name: &str, selected: bool,
    callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    el().key(key).role("button").label(label).help(label).focusable(true).size(36.0, 36.0).center().radius(8.0)
        .fill(if selected { appearance::mix(t.accent, t.surface, 0.12) } else { t.surface })
        .hover_fill(t.row).focus_ring(2.0, 2.0, t.ink).child(icon(s, name, 20.0, if selected { t.ink } else { t.muted })).on_press(callback)
}
pub(crate) fn toggle_popup(s: &mut State, popup: Popup, tx: &mut Tx) {
    s.shell.popup = (s.shell.popup != Some(popup)).then_some(popup);
    if s.shell.popup == Some(Popup::Interface) { crate::upload_storage::refresh(s); }
    if s.shell.popup.is_some() {
        let first = if option_trigger(popup).is_some() {
            sidebar_options(s).into_iter().find(|item| item.enabled).map_or("dock-popup", |item| item.key)
        } else { "popup-close" };
        tx.focus(first, if popup == Popup::Interface { tx.focus_visible() } else { true });
    }
}
pub fn close(s: &mut State, tx: &mut Tx) {
    let trigger = match s.shell.popup {
        Some(Popup::Profile) => "profile-trigger",
        other => other.and_then(option_trigger).map_or("settings-trigger", |(key, _)| key),
    };
    let ring=if s.shell.popup==Some(Popup::Interface){tx.focus_visible()}else{true};
    s.shell.popup = None; tx.focus(trigger, ring);
}
pub fn input_key(s: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    if finder::composing(s) || s.retention.removal.is_some() { return false; }
    if s.startup.configured { let status = s.startup.status(); if !status.ready || status.error.is_some() { return false; } }
    if s.pins.limit_open || s.controls.stop_thread.is_some() || s.models.open || s.commands.open || s.rename.open || s.choosing_project || s.schedules.editor.is_some() || s.schedules.confirmation.is_some() || crate::workspace_rail::modal_open(s) { return false; }
    if crate::responsive::input_key(s,event,tx){return true;}
    if s.project_browser.open && s.shell.popup.is_none() { return crate::project_browser::input_key(s, event, tx); }
    if crate::attachments::is_document_preview(s){return crate::attachment_preview::input_key(s,event,tx);}
    if finder::shortcuts(s,event,tx){return true;}
    // The full-width search owns keyboard routing while it covers the document.
    // Never let Ctrl+Enter reach the hidden conversation composer.
    if s.finder.active {
        if event.mods.alt && !event.mods.cmd && !event.mods.shift {
            match event.key {
                rune::Key::Left => { crate::route_history::go(s, false, tx); return true; }
                rune::Key::Right => { crate::route_history::go(s, true, tx); return true; }
                _ => {}
            }
        }
        return finder::input_key(s, event, tx);
    }
    if s.moonlight.is_some() {
        if event.key == rune::Key::Escape && s.shell.popup.is_none() && !s.preview.open {
            crate::moonlight::close(s, tx);
            return true;
        }
        return false;
    }
    if s.proposals.visible { return crate::proposals::input_key(s, event, tx); }
    if s.schedules.visible { return crate::schedule_ui::input_key(s, event, tx); }
    if s.plugins.visible { return event.key==rune::Key::Escape && crate::calendar::dismiss_preview(s); }
    if s.shell.popup.is_none() && !s.preview.open && event.mods.cmd && !event.mods.alt && !event.mods.shift {
        match &event.key {
            rune::Key::Text(value) if value.eq_ignore_ascii_case("n") => { crate::project_create::choose(s, tx); return true; }
            rune::Key::Text(value) if value.eq_ignore_ascii_case("j") => { crate::project_browser::open(s, tx); return true; }
            rune::Key::Command('n') => { crate::project_create::choose(s, tx); return true; }
            rune::Key::Command('j') => { crate::project_browser::open(s, tx); return true; }
            _ => {}
        }
    }
    if s.shell.popup.is_none() && !s.preview.open && event.mods.cmd && event.mods.shift && !event.mods.alt
        && (matches!(&event.key, rune::Key::Text(value) if value.eq_ignore_ascii_case("n")) || matches!(event.key, rune::Key::Command('n'))) {
        crate::project_create::current(s, tx); return true;
    }
    if s.shell.popup.is_none() && !s.preview.open && event.mods.alt && !event.mods.cmd && !event.mods.shift {
        match event.key {
            rune::Key::Left => { crate::route_history::go(s, false, tx); return true; }
            rune::Key::Right => { crate::route_history::go(s, true, tx); return true; }
            _ => {}
        }
    }
    if crate::compose_ui::input_key(s, event, tx) { return true; }
    if s.shell.popup.is_none() && !s.preview.open && !s.replay_mode && s.thread.is_some() && event.mods.cmd
        && (matches!(&event.key, rune::Key::Text(value) if value.eq_ignore_ascii_case("f")) || matches!(event.key, rune::Key::Command('f'))) {
        s.navigation.open = true; tx.focus("message-find", true); return true;
    }
    // App fallback only: text fields consume slash before this handler, so the
    // visible keyboard hint never steals slashes from search, drafts or IME.
    if s.shell.popup.is_none() && !event.mods.cmd && !event.mods.alt
        && matches!(&event.key, rune::Key::Text(value) if value == "/") {
        finder::activate(s, tx); return true;
    }
    finder::input_key(s, event, tx)
}
pub fn rail(s: &State, viewport: (f32, f32)) -> El { crate::workspace_rail::view(s, viewport) }
pub(crate) fn unread(s: &State, session: &crate::client::Session) -> bool {
    crate::catch_up::unread(s, session)
}
fn status(s: &State, label: &str, state: &str) -> El {
    let (mut ink, fill) = s.preferences.badge(state);
    let mut pill = row().key(format!("badge-{state}")).gap(6.0).center_y().px(6.0).py(4.0).radius(10.0).fill(fill);
    if state == "idle" && s.preferences.mode == Mode::Light {
        let card = s.preferences.light_cards();
        ink = card.neutral_ink;
        pill = pill.fill(card.neutral).border(1.0, card.neutral_edge);
    }
    if state != "unread" { pill = pill.child(el().size(4.0, 4.0).radius(2.0).fill(ink)); }
    pill.child(text(label).font(TextStyle::new(10.0, if state == "unread" { 600.0 } else { 500.0 }).lh(15.5)).color(ink))
}
// src/styles.css --motion-fast, CSS ease. Only animate paint, never geometry.
fn sidebar_motion() -> rune::Anim {
    rune::Curve::tween(0.12, rune::Easing::cubic(0.25, 0.1, 0.25, 1.0)).into()
}
// Sidebar tools use the same 30px boxes / 16px Lucide strokes as Electron.
pub(crate) fn sidebar_tool(s: &State, key: &str, label: &str, name: &str, header: bool,
    callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    el().key(key).role("button").label(label).help(label).focusable(true).size(30.0, 30.0).center().radius(if header { 8.0 } else { 7.0 })
        .hover_fill(if header { t.hover } else { t.row }).focus_ring(2.0, 2.0, t.ink)
        .hover_motion(sidebar_motion(), sidebar_motion())
        .child(icon(s, name, 16.0, if header { t.text } else { t.muted })).on_press(callback)
}
pub(crate) fn document_status(label: &str, ink: rune::Color) -> El {
    row().role("status").label(label).gap(8.0).center_y()
        .child(el().size(6.0, 6.0).radius(3.0).fill(ink).a11y_hidden())
        .child(text(label).font(TextStyle::new(12.0, 500.0)).color(ink))
}

pub(crate) fn document_header(s: &State, project: Option<&str>, symbol: &str, label: &str, status: Option<El>) -> El {
    let t = s.preferences.theme();
    let small = crate::responsive::small(s);
    let mut bar = row().w_full().h(57.0).px(if small { 12.0 } else { 24.0 }).gap(if small { 6.0 } else { 9.0 })
        .center_y().border_sides([0.0, 0.0, 1.0, 0.0], t.rule);
    if let Some(project) = project {
        if !small {
            bar = bar.child(el().size(24.0, 24.0).radius(7.0).fill(appearance::mix(t.accent, t.surface, 0.09)).center()
                .child(text("#").font(TextStyle::new(14.0, 500.0)).color(t.ink)).a11y_hidden());
        }
        bar = bar.child(text(project).help(project).font(TextStyle::new(13.0, 500.0)).color(t.subtle).min_w(0.0).max_w(if small { 90.0 } else { 300.0 }).truncate())
            .child(icon(s, "ChevronRight", 13.0, t.subtle));
    }
    bar = bar.child(icon(s, symbol, 15.0, t.ink))
        .child(text(label).help(label).font(TextStyle::new(13.0, 600.0)).color(t.text).min_w(0.0).truncate())
        .child(el().grow(1.0));
    if let Some(status) = status { bar = bar.child(status); }
    bar
}

fn toggle_groups(s: &mut State) {
    let selection=crate::thread_limits::Selection::new(s);
    let names: Vec<_> = s.projects.iter().filter(|p| p.sessions.iter().any(|session| selection.visible(s, session))).map(|p| p.name.clone()).collect();
    let expand = !names.is_empty() && names.iter().all(|name| s.preferences.collapsed.contains(name));
    for name in names { if expand { s.preferences.collapsed.remove(&name); } else { s.preferences.collapsed.insert(name); } }
    s.save_preferences();
}
fn project_activity(s: &State, count: usize, project: &str) -> El {
    let (ink, fill) = s.preferences.badge("working");
    let slot = el().size(48.0, 26.0).center();
    if count == 0 { return slot.a11y_hidden(); }
    let mut matrix = col().size(12.0, 12.0).gap(1.5);
    const WAVE: &[rune::Beat] = &[rune::Beat::new(0.0).opacity(0.3).scale(0.65), rune::Beat::new(0.585), rune::Beat::new(1.3).opacity(0.3).scale(0.65)];
    for y in 0..3 {
        let mut dots = row().gap(1.5);
        for x in 0..3 { dots = dots.child(el().key(format!("activity-{project}-{x}-{y}")).size(3.0, 3.0).radius(0.7).fill(ink).opacity(0.8)
            .sequence(rune::Sequence::new(WAVE).delay(f64::from(x + y) * 0.1).repeating())); }
        matrix = matrix.child(dots);
    }
    slot.child(row().role("img").label(format!("{count} working {}", if count == 1 { "session" } else { "sessions" })).size(48.0, 22.0).center().gap(4.0).radius(10.0).fill(fill)
        .child(matrix.a11y_hidden()).child(text(if count > 99 { "99+".into() } else { count.to_string() }).font(TextStyle::new(10.0, 500.0).lh(18.0)).color(ink)))
}
fn filter_tab(s: &State, filter: Filter, label: &str) -> El {
    let t = s.preferences.theme(); let selected = s.preferences.filter == filter;
    let mut copy = col().h(18.6).child(text(label).font(TextStyle::new(14.0, 520.0).lh(18.6))
        .color(if selected { if s.preferences.mode == Mode::Light { t.ink } else { appearance::mix(t.accent, t.text, 0.75) } } else { t.muted }).group_color(t.text));
    if selected { copy = copy.child(el().key("filter-underline").absolute(0.0, 28.8).w_full().h(2.0).fill(t.accent)); }
    el().key(format!("filter-{label}")).role("button").label(label).checked(selected).focusable(true)
        .h(43.0).center().hover_group().focus_ring(2.0, 2.0, t.ink).child(copy)
        .on_press(move |s: &mut State| { s.preferences.filter = filter; s.finder.clear(); s.save_preferences(); })
}
pub(crate) fn thread_line(s: &State, active: bool) -> (f32, rune::Color) {
    let t = s.preferences.theme();
    if active {
        (2.5, if s.preferences.mode == Mode::Light { s.preferences.light_cards().selection_ink } else { t.accent })
    } else {
        (1.5, appearance::mix(t.subtle, t.surface, 0.65))
    }
}
pub(crate) fn tree_branch(s: &State, prefix: &str, id: impl std::fmt::Display, height: f32, selected: bool, last: bool, continues: bool) -> El {
    let (width, connector) = thread_line(s, selected);
    let mut branch = el().key(format!("{prefix}-branch-{id}")).w(13.0).h(height).instant_changes().instant_entrances().transition(rune::Transition::none()).frame_motion(rune::Anim::INSTANT)
        .child(el().key(format!("{prefix}-elbow-{id}")).absolute(-1.0, 0.0).size(14.0, height / 2.0 + 1.0).transition(rune::Transition::none()).frame_motion(rune::Anim::INSTANT)
        .border_sides([0.0, 0.0, width, width], connector).corners([0.0, 0.0, 0.0, 11.0]));
    if !last {
        let (stem_width, ink) = thread_line(s, continues);
        let start = if selected { height / 2.0 - 10.0 } else { 0.0 };
        branch = branch.child(el().key(format!("{prefix}-stem-{id}")).absolute(-1.0, start).size(stem_width, height - start).frame_motion(rune::Anim::INSTANT).fill(ink));
    }
    branch
}
fn thread_row(s: &State, project: usize, index: usize, flat: usize, last: bool, continues: bool) -> El {
    const HEIGHT: f32 = 42.0;
    let session = &s.projects[project].sessions[index]; let t = s.preferences.theme();
    let selected = s.thread.is_some() && s.thread == session.thread_id; let is_unread = unread(s, session);
    let selection = (selected && s.preferences.mode == Mode::Light).then(|| s.preferences.light_cards());
    let label = match session.status.as_str() { "working" => "Working", "input" => "Input requested", "permission" => "Permission needed", "error" => "Error", _ => "Idle" };
    let session = session.clone();
    let pinned = session.thread_id.as_ref().is_some_and(|id| s.pins.ids.contains(id));
    let pin_id = session.thread_id.clone();
    let actions = row().gap(4.0).center_y().child(el().key(format!("thread-pin-{flat}")).role("button")
        .label(format!("{} {}", if pinned { "Unpin" } else { "Pin" }, session.title)).checked(pinned).help(if pinned { "Unpin from Active" } else { "Keep this thread in Active" })
        .focusable(true).size(26.0, 28.0).center().radius(5.0).hover_fill(t.row).focus_ring(2.0, 1.0, t.ink)
        .child(icon(s, "Pin", 13.0, if pinned { t.ink } else { t.subtle }))
        .on_press(move |s: &mut State,tx:&mut Tx| { if let Some(id) = &pin_id { crate::pins::toggle_for(s, id,tx); } }));
    let menu_session = session.clone(); let menu_anchor = format!("thread-{flat}");
    let attention = is_unread || ["input", "permission", "error"].contains(&session.status.as_str());
    // Match Electron's reserved status column, including rows without a pill.
    let sidebar = crate::sidebar_resize::width(s.preferences.sidebar_width, s.responsive.width).min(s.responsive.width);
    let mut flags = row().min_w((sidebar * 0.22).clamp(74.0, 105.0)).justify_end().gap(5.0).center_y();
    if is_unread { flags = flags.child(status(s, "Unread", "unread")); }
    if session.thread_id.as_ref().is_some_and(|id| crate::later::contains(s, id)) { flags = flags.child(status(s, "Later", "idle")); }
    if session.status != "idle" { flags = flags.child(status(s, label, &session.status)); }
    let body = row().key(format!("thread-{flat}")).role("button").label(format!("Open conversation {} · {label}{}", session.title, if is_unread { " · Unread response" } else { "" }))
        .focusable(true).no_focus_ring().grow(1.0).min_w(0.0).h(HEIGHT).gap(10.0).center_y()
        .child(col().grow(1.0).min_w(0.0)
            .child(text(session.title.clone()).key(format!("thread-title-{flat}")).font(TextStyle::new(14.0, if attention { 560.0 } else { 460.0 }).lh(22.0))
                .color(if selected || attention { t.text } else { t.muted })
                .group_color(t.text).group_motion(sidebar_motion(), sidebar_motion()).w_full().truncate().help_when_truncated(session.title.clone())))
        .child(flags)
        .on_secondary_press_local_handler(rune::PointerHandler::new(move |s: &mut State, _, tx| crate::thread_windows::menu(s, menu_session.clone(), menu_anchor.clone(), tx)))
        .on_press(move |s: &mut State, tx: &mut Tx| { open_thread(s, session.clone(), tx); s.project = project; });
    let branch = tree_branch(s, "thread", flat, HEIGHT, selected, last, continues);
    let content = row().key(format!("thread-content-{flat}")).hover_group().grow(1.0).min_w(0.0).h(HEIGHT).gap(10.0).pl(8.0).center_y().radius(7.0)
        .focus_visible_within_ring(1.0, -1.0, t.muted).focus_within_ring_except(format!("thread-pin-{flat}"));
    let content = match selection {
        Some(card) => content.fill(card.selection).border(1.0, card.neutral_edge),
        None => content.fill(if selected { t.row } else { t.surface }),
    };
    let mut content = content.child(body).child(actions);
    if selected {
        content = content.child(crate::accent_card::frame(format!("thread-selection-{flat}"), 7.0, t.surface.alpha(0.0), thread_line(s, true).1)
            .absolute(0.0, 0.0).h_full().inert().a11y_hidden());
    }
    row().key(format!("thread-row-{flat}")).w_full().min_h(HEIGHT).child(branch).child(content)
}
pub fn browser(s: &State) -> El {
    let t = s.preferences.theme();
    let selection=crate::thread_limits::Selection::new(s);
    let mut list = col().key("thread-projects").w_full().gap(4.0).pb(16.0); let mut flat = 0; let mut shown = 0;
    {
        let groups: Vec<(String, Vec<(usize, usize, usize)>)> = if s.preferences.state_groups {
            ["Working", "Attention", "Idle"].into_iter().map(|label| {
                let rows = s.projects.iter().enumerate().flat_map(|(p, project)| project.sessions.iter().enumerate().map(move |(i, _)| (p, i)))
                    .enumerate().filter_map(|(f, (p, i))| {
                        let session = &s.projects[p].sessions[i];
                        let group = if session.status == "working" { "Working" } else if session.status != "idle" || unread(s, session) { "Attention" } else { "Idle" };
                        (group == label && selection.visible(s, session)).then_some((p, i, f))
                    }).collect();
                (label.into(), rows)
            }).collect()
        } else {
            s.projects.iter().enumerate().map(|(p, project)| {
                let rows = project.sessions.iter().enumerate().filter_map(|(i, session)| {
                    let f = flat; flat += 1; selection.visible(s, session).then_some((p, i, f))
                }).collect(); (project.name.clone(), rows)
            }).collect()
        };
        for (name, rows) in groups {
            if rows.is_empty() { continue; } shown += rows.len();
            let collapsed = s.preferences.collapsed.contains(&name); let key = name.clone();
            let project_index = rows[0].0; let project_anchor = format!("collapse-{name}");
            let project = &s.projects[project_index];
            let working = project.sessions.iter().filter(|session| session.agent_count > 0).count();
            let attention = project.sessions.iter().filter(|session| ["input", "permission", "error"].contains(&session.status.as_str())).count();
            let unread_count = project.sessions.iter().filter(|session| unread(s, session)).count();
            let mut pills = row().gap(6.0).center_y();
            if s.preferences.state_groups {
                let count = rows.len();
                pills = pills.child(status(s, &format!("{count} {}", if count == 1 { "thread" } else { "threads" }), "idle"));
            } else if working > 0 {
                pills = pills.child(project_activity(s, working, &name));
            }
            if !s.preferences.state_groups && attention > 0 {
                let (ink, fill) = s.preferences.badge("input");
                pills = pills.child(row().gap(5.0).px(9.0).py(2.0).center_y().radius(10.0).fill(fill)
                    .child(icon(s, "CircleAlert", 12.0, ink)).child(text(attention.to_string()).font(font(11.0)).color(ink)));
            }
            let heading = row().key(format!("collapse-{name}")).role("button").label(format!("{} {name}", if collapsed { "Expand" } else { "Collapse" }))
                    .expanded(!collapsed).controls(format!("rows-{name}")).focusable(true).focus_ring(2.0, 1.0, t.ink).grow(1.0).min_w(0.0).min_h(50.0).py(12.0).gap(14.0).center_y().radius(7.0)
                    .child(icon(s, if collapsed { "ChevronRight" } else { "ChevronDown" }, 14.0, t.subtle))
                    .child(text(name.clone()).key(format!("project-name-{name}")).font(TextStyle::new(15.0, 635.0).lh(24.0)).color(t.text).grow(1.0).min_w(0.0).self_start().truncate())
                    .child(pills)
                    .on_secondary_press_local_handler(rune::PointerHandler::new(move |s: &mut State, _, tx| { if !s.preferences.state_groups { crate::read_actions::project_menu(s, project_index, project_anchor.clone(), tx); } }))
                    .on_press(move |s: &mut State| { if !s.preferences.collapsed.remove(&key) { s.preferences.collapsed.insert(key.clone()); } s.save_preferences(); });
            let heading = heading.hover_fill(if s.preferences.mode == Mode::Light { t.row } else { appearance::mix(t.row, t.surface, 0.35) })
                .hover_motion(sidebar_motion(), sidebar_motion());
            let mut header = row().key(format!("project-heading-{name}")).w_full().px(2.0).gap(6.0).center_y().child(heading);
            if !s.preferences.state_groups && unread_count > 0 {
                let (ink, fill) = s.preferences.badge("unread"); let sessions = project.sessions.clone();
                header = header.child(el().key(format!("project-unread-{name}")).role("button").label(format!("{unread_count} unread responses in {name}; mark project read"))
                    .help("Mark all project responses as read").focusable(true).h(24.0).px(7.0).center().radius(10.0).fill(fill).hover_fill(appearance::mix(ink, t.surface, 0.2))
                    .focus_ring(2.0, 2.0, t.ink).child(text(format!("{unread_count} unread")).font(font(11.0)).color(ink))
                    .on_press(move |s: &mut State| crate::read_actions::many(s, sessions.clone(), false)));
            }
            if !s.preferences.state_groups {
                let id = project.id.clone();
                header = header.child(sidebar_tool(s, &format!("project-create-{name}"), &format!("New session in {name}"), "Plus", false,
                    move |s, tx| crate::project_create::open(s, &id, tx)).size(26.0, 26.0).disabled(s.demo || !crate::identity::valid_id(&project.id)));
            }
            // Resolve the path in visible order, after filters and grouping.
            let active = s.thread.as_ref().and_then(|id| rows.iter().position(|&(p, i, _)| s.projects[p].sessions[i].thread_id.as_ref() == Some(id)));
            if !collapsed {
                let (width, ink) = thread_line(s, active.is_some());
                header = header.child(el().key(format!("project-stem-{name}")).absolute(8.0, 37.0).size(width, 13.0).instant_changes().instant_entrances().transition(rune::Transition::none()).frame_motion(rune::Anim::INSTANT).fill(ink));
            }
            let mut group = col().key(format!("group-{name}")).w_full().child(header);
            if !collapsed {
                let mut children = col().key(format!("rows-{name}")).w_full().pl(9.0).pr(2.0).pb(9.0);
                let count = rows.len();
                for (n, (p, i, f)) in rows.into_iter().enumerate() {
                    children = children.child(thread_row(s, p, i, f, n + 1 == count, active.is_some_and(|end| n < end)));
                }
                group = group.child(children);
            }
            list = list.child(group);
        }
        if shown == 0 { list = list.child(text("No matching sessions\nChoose All to see idle threads.").font(font(12.0)).color(t.muted).w_full().wrap().padding(24.0)); }
    }
    let search = el().key("sidebar-search").role("button").label("Search projects or sessions").help("Search threads · Ctrl+K").focusable(true)
        .controls("search-workspace").expanded(s.finder.active).w_full().h(42.0).py(10.0).pl(38.0).pr(35.0).radius(9.0).fill(t.row)
        .focus_ring(2.0, 1.0, t.ink)
        .child(text("Search projects or sessions…").font(TextStyle::new(14.0, 450.0).lh(22.0)).color(t.muted).w_full().truncate())
        .child(icon(s, "Search", 15.0, t.subtle).absolute(13.0, 13.0))
        .child(el().pin(None,Some(10.0),Some(13.0),None).size(19.0, 20.6).radius(4.0).border(1.0, t.rule).center().a11y_hidden()
            .child(text("/").font(font(12.0)).color(t.subtle))).on_press(finder::activate);
    let mut tabs = row().gap(16.0).w_full().flex_wrap();
    for (filter, label) in [(Filter::Active, "Active"), (Filter::All, "All"), (Filter::Working, "Working"), (Filter::Attention, "Attention"), (Filter::Recent, "Recent"), (Filter::Later, "Later")] {
        tabs = tabs.child(filter_tab(s, filter, label));
    }
    col().key("thread-sidebar").role("navigation").label("Conversations").w(430.0).h_full().px(21.0).pt(23.0).radius(14.0).fill(t.surface).border(1.0, t.rule)
        .child(row().w_full().h(30.0).gap(4.0).center_y()
            .child(text("Threads").key("threads-title").font(TextStyle::new(20.0, 730.0).lh(25.0).tracking(-0.48)).color(t.text).grow(1.0))
                .child(sidebar_tool(s, "search-titles", "Advanced search · Ctrl+K", "SearchCode", true, finder::activate))
                .child(sidebar_tool(s, "new-conversation", "New thread / OpenCode session", "Plus", true, crate::project_create::choose).disabled(s.demo || s.projects.iter().all(|p| !crate::identity::valid_id(&p.id))))
                .child(sidebar_tool(s, "discover-projects", "Add project or channel", "FolderPlus", true, crate::project_browser::open))
                .child(options_button(s, Popup::Threads)))
        .child(el().h(16.0)).child(search).child(el().h(8.0)).child(tabs.h(43.0)).child(el().h(9.0))
        .child(if let Some(error) = &s.later.borrow().error { text(error).key("later-error").role("alert").font(font(11.0)).color(t.danger).w_full().wrap() } else { el() })
        .child(if let Some(error) = &s.manual_unread.borrow().error { text(error).key("manual-unread-error").role("alert").font(font(11.0)).color(t.danger).w_full().wrap() } else { el() })
        .child(list.grow(1.0).min_h(0.0).scroll(ScrollSpec::default()))
}
pub(crate) fn avatar(s: &State, size: f32) -> El {
    let t = s.preferences.theme(); let base = el().size(size, size).radius(size / 2.0).clip_rounded(size / 2.0).fill(appearance::mix(t.accent, t.surface, 0.22)).center();
    if let Some(image) = s.identity.avatar.as_ref().filter(|image| image.size().is_some() && image.error().is_none()) { base.key("discord-avatar").pixels_fit(image.pixels(), rune::SurfaceFit::Fill) }
    else if let Some(profile) = &s.identity.profile {
        let initials: String = profile.display_name.split_whitespace().take(2).filter_map(|word| word.chars().next()).flat_map(char::to_uppercase).collect();
        base.child(text(initials).font(TextStyle::new(if size <= 30.0 { 12.0 } else { 17.0 }, 600.0)).color(t.ink))
    } else { base.child(icon(s, "UserRound", if size <= 30.0 { 17.0 } else { 23.0 }, t.ink)) }
}

pub(crate) struct SidebarOption {
    pub key: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub enabled: bool,
    pub run: fn(&mut State, &mut Tx),
}

fn option_trigger(popup: Popup) -> Option<(&'static str, &'static str)> {
    match popup {
        Popup::Threads => Some(("thread-options", "Thread options")),
        Popup::Schedules => Some(("schedule-options", "Schedule options")),
        Popup::Proposals => Some(("proposal-options", "Proposal options")),
        _ => None,
    }
}
pub(crate) fn options_button(s: &State, popup: Popup) -> El {
    let t = s.preferences.theme(); let (key, label) = option_trigger(popup).expect("sidebar menu");
    sidebar_tool(s, key, label, "EllipsisVertical", true, move |s, tx| toggle_popup(s, popup, tx))
        .fill(if s.shell.popup == Some(popup) { t.row } else { t.surface })
        .expanded(s.shell.popup == Some(popup)).controls("dock-popup")
        .on_key(move |s: &mut State, e, tx| {
            if e.mods != rune::Mods::default() || !matches!(e.key, rune::Key::Down | rune::Key::Enter) { return false; }
            if !tx.key_repeat() { toggle_popup(s, popup, tx); }
            true
        })
}
fn sidebar_options(s: &State) -> Vec<SidebarOption> {
    if s.shell.popup == Some(Popup::Schedules) { return crate::schedule_ui::options(s); }
    if s.shell.popup == Some(Popup::Proposals) { return crate::proposals::options(s); }
    let mut options = Vec::new();
    if !s.preferences.state_groups {
        let selection = crate::thread_limits::Selection::new(s);
        let mut visible = s.projects.iter().filter(|p| p.sessions.iter().any(|r| selection.visible(s, r))).peekable();
        let enabled = visible.peek().is_some();
        let expand = enabled && visible.all(|p| s.preferences.collapsed.contains(&p.name));
        options.push(SidebarOption {
            key: "toggle-projects", enabled,
            label: if expand { "Expand all" } else { "Collapse all" },
            icon: if expand { "ChevronsUpDown" } else { "ChevronsDownUp" },
            run: |s, _| toggle_groups(s),
        });
    }
    options.push(SidebarOption {
        key: "mark-all-read-toolbar", label: "Mark all as read", icon: "CheckCheck",
        enabled: s.projects.iter().flat_map(|p| &p.sessions).any(|r| unread(s, r)),
        run: |s, _| crate::read_actions::all(s),
    });
    options.push(SidebarOption {
        key: if s.preferences.state_groups { "group-project" } else { "group-state" },
        label: if s.preferences.state_groups { "Group by project" } else { "Group by state" },
        icon: "Group", enabled: true,
        run: |s, _| { s.preferences.state_groups = !s.preferences.state_groups; s.save_preferences(); },
    });
    options.push(SidebarOption {
        key: "manage-conversations", label: "Manage threads", icon: "Archive",
        enabled: !s.demo, run: crate::retention::open,
    });
    options
}

fn sidebar_options_key(s: &mut State, e: &rune::KeyEvent, tx: &mut Tx) -> bool {
    use rune::Key;
    if e.mods != rune::Mods::default() || !matches!(e.key, Key::Up | Key::Down | Key::Home | Key::End) { return false; }
    let keys: Vec<_> = sidebar_options(s).into_iter().filter(|item| item.enabled).map(|item| item.key).collect();
    if keys.is_empty() { return true; }
    let current = keys.iter().position(|key| Some(*key) == tx.focused()).unwrap_or(0);
    let index = match e.key {
        Key::Home => 0,
        Key::End => keys.len() - 1,
        Key::Up => (current + keys.len() - 1) % keys.len(),
        _ => (current + 1) % keys.len(),
    };
    tx.focus(keys[index], true);
    true
}

pub fn popup(s: &State, viewport:(f32,f32)) -> El {
    let Some(popup) = s.shell.popup else { return el(); }; let t = s.preferences.theme();
    if matches!(popup, Popup::Interface | Popup::Storage) {return crate::interface_popup::view(s,viewport);}
    if popup == Popup::Profile {return crate::profile_popup::view(s,viewport);}
    if let Some((trigger, title)) = option_trigger(popup) {
        let items = sidebar_options(s);
        // Include the CSS border in the inset: Rune paints borders inside the box.
        let mut menu = col().key("dock-popup").role("menu").label(title).focusable(!items.iter().any(|i| i.enabled)).w(160.0).padding(6.0).radius(10.0).fill(t.surface).border(1.0, t.rule)
            .shadow(8.0, 28.0, rune::Color::BLACK.alpha(0.2)).frame_motion(rune::Anim::INSTANT)
            .anchored_fit(trigger, Side::Bottom, Align::End, 6.0).anchored_margin(12.0)
            .focus_return(trigger).modal_tx(true, close).on_key_preview(sidebar_options_key);
        for SidebarOption { key, label, icon: glyph, enabled, run } in items {
            let item = row().key(key).role("menuitem").label(label).focusable(enabled).disabled(!enabled)
                .w_full().h(38.0).gap(11.0).px(10.0).center_y().radius(6.0)
                .focus_fill(t.row).hover_fill(t.row).focus_ring(1.0, -1.0, t.ink)
                .on_hover_change(move |_: &mut State, inside, tx| { if inside && enabled { tx.focus(key, false); } })
                .child(icon(s, glyph, 16.0, t.muted))
                .child(text(label).font(TextStyle::new(13.0, 480.0).lh(20.0)).color(if enabled { t.text } else { t.subtle }));
            menu = menu.child(crate::dialogs::press(item, move |s, tx| {
                if enabled { close(s, tx); run(s, tx); }
            }));
        }
        return menu;
    }
    let (title, trigger, content) = match popup {
        Popup::Desktop => ("Desktop notifications", "settings-trigger", crate::desktop::settings(s)),
        _ => return el(), // The keyboard reference mounts over the full window.
    };
    let mut body = col().w_full().gap(12.0).padding(18.0).child(content);
    if let Some(error) = &s.shell.error { body = body.child(text(error.clone()).role("alert").font(font(10.0)).color(t.danger).w_full().wrap()); }
    col().key("dock-popup").role("dialog").label(title).w(if popup == Popup::Profile { 360.0 } else { 380.0 }).max_h(610.0).fill(t.surface).border(1.0, appearance::mix(t.muted, t.surface, 0.25)).radius(15.0)
        .anchored_fit(trigger, if popup == Popup::Threads { Side::Bottom } else { Side::Right }, Align::End, 12.0)
        .focus_return(trigger).modal_tx(true, close)
        .child(row().w_full().padding(14.0).center_y().gap(8.0)
            .child(text(title).font(TextStyle::new(13.0, 500.0)).color(t.text).grow(1.0).min_w(0.0).wrap())
            .child(icon_button(s, "popup-close", "Close menu", "X", false, close)))
        .child(body.min_h(0.0).scroll(ScrollSpec::default()))
}

#[cfg(test)]
mod thread_sidebar_tests {
    use super::*;
    use rune::{Env, Runtime};
    fn runtime(mode: Mode) -> Runtime<State> {
        let mut s = crate::initial(); s.demo = true; s.replay_mode = false;
        s.preferences = appearance::Preferences { mode, dark: appearance::Dark::Charcoal, ..Default::default() };
        s.projects = vec![crate::client::Project { id: "100000000000000010".into(), name: "ThreadDeck".into(), sessions: ["working", "input", "idle"].into_iter().enumerate().map(|(i, status)| crate::client::Session {
            id: format!("session-{i}"), title: format!("Thread {i}"), thread_id: Some(format!("10000000000000000{}", i + 1)), guild_id: None,
            status: status.into(), updated_at: 1, response_at: None, agent_count: if status == "working" { 1 } else { 0 },
        }).collect() }];
        let mut rt = Runtime::new(s, |s, cx| el().w_full().h_full().child(browser(s)).child(popup(s,cx.window_size())), (430.0, 916.0), Env::new(true, 1.0));
        rt.frame(0.0); rt
    }
    fn click(rt: &mut Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}")); rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(1.0 / 60.0);
    }
    #[test] fn toolbar_actions_share_the_heading_and_leave_room_for_threads() {
        for mode in [Mode::Dark, Mode::Light] {
            let rt = runtime(mode);
            let rect = |key| rt.presented(key).unwrap().0;
            for key in ["search-titles", "new-conversation", "discover-projects", "thread-options"] {
                let r = rect(key);
                assert_eq!([r[2], r[3]], [30.0, 30.0]);
                assert_eq!(r[1], rect("thread-options")[1]);
                assert!((r[1] - rect("threads-title")[1]).abs() < 4.0);
            }
            assert_eq!(rect("sidebar-search")[1], 69.0);
            assert_eq!(rect("project-name-ThreadDeck")[0], rect("thread-title-0")[0]);
            assert!(rt.find("toggle-projects").is_none());
            assert!(rt.find("overview-working").is_none());
        }
    }
    #[test] fn selected_path_meets_the_card_and_stops_at_the_selected_thread() {
        for mode in [Mode::Dark, Mode::Light] {
            let mut rt = runtime(mode);
            rt.update(|s, _| {
                s.preferences.filter = Filter::All;
                s.thread = s.projects[0].sessions[1].thread_id.clone();
            });
            rt.frame(0.0);
            let rect = |key| rt.presented(key).unwrap().0;
            let card = rect("thread-content-1");
            let elbow = rect("thread-elbow-1");
            assert_eq!(rect("thread-selection-1-accent"), [card[0], card[1], 4.0, card[3]]);
            assert_eq!(elbow[0] + elbow[2], card[0]);
            assert_eq!(rect("project-stem-ThreadDeck")[2], 2.5);
            assert_eq!(rect("thread-stem-0")[2], 2.5);
            assert_eq!(rect("thread-stem-1")[2], 1.5);
            assert!(rt.presented("thread-stem-2").is_none());
        }
    }
    #[test] fn collapse_reopen_keeps_connectors_at_the_project_not_an_unrelated_old_position() {
        for mode in [Mode::Dark, Mode::Light] {
            let mut rt = runtime(mode);
            let initial = rt.presented("thread-elbow-0").unwrap().0;
            for _ in 0..3 {
                click(&mut rt, "thread-options"); click(&mut rt, "toggle-projects"); assert!(rt.state.preferences.collapsed.contains("ThreadDeck"));
                click(&mut rt, "thread-options"); click(&mut rt, "toggle-projects"); assert!(!rt.state.preferences.collapsed.contains("ThreadDeck"));
                assert_eq!(rt.presented("thread-elbow-0").unwrap().0, initial);
                // `moving` includes inherited colour tracks; assert the actual
                // presented geometry on every intermediate frame instead.
                for _ in 0..20 {
                    for element in rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("thread-elbow-") || k.starts_with("project-stem-"))) {
                        assert_eq!(element.rect, element.target, "{:?}", element.key);
                    }
                    assert_eq!(rt.presented("thread-elbow-0").unwrap().0, initial);
                    rt.frame(1.0 / 60.0);
                }
            }
        }
    }
    #[test] fn grouping_is_a_compact_menu_and_closes_after_selection() {
        let mut rt = runtime(Mode::Dark); click(&mut rt, "thread-options");
        assert!(rt.state.shell.popup == Some(Popup::Threads));
        assert_eq!(rt.presented("dock-popup").unwrap().0[2], 160.0);
        click(&mut rt, "group-state"); assert!(rt.state.preferences.state_groups); assert!(rt.state.shell.popup.is_none());
        assert!(rt.find("group-Working").is_some());
        click(&mut rt, "thread-options"); click(&mut rt, "group-project");
        assert!(!rt.state.preferences.state_groups); assert!(rt.state.shell.popup.is_none());
    }
    #[test] fn keyboard_grouping_previews_options_without_applying_until_enter() {
        for mode in [Mode::Dark, Mode::Light] {
            let mut rt = runtime(mode);
            let press = |rt: &mut Runtime<State>, key| {
                rt.key(rune::KeyEvent { key, mods: Default::default() }); rt.frame(0.0);
            };
            let focused = |rt: &Runtime<State>, key: &str| rt.elements().iter()
                .any(|e| e.key.as_deref() == Some(key) && e.focused && !e.inert);
            rt.update(|_, tx| tx.focus("thread-options", true)); rt.frame(0.0);
            press(&mut rt, rune::Key::Down);
            assert!(focused(&rt, "toggle-projects"));
            press(&mut rt, rune::Key::End);
            assert!(focused(&rt, "group-state") && !rt.state.preferences.state_groups);
            press(&mut rt, rune::Key::Escape);
            assert!(focused(&rt, "thread-options") && !rt.state.preferences.state_groups);
            press(&mut rt, rune::Key::Enter);
            press(&mut rt, rune::Key::Down);
            press(&mut rt, rune::Key::Enter);
            assert!(focused(&rt, "thread-options") && rt.state.preferences.state_groups);
        }
    }
    #[test] fn pin_action_does_not_open_or_change_the_selected_conversation() {
        let mut rt = runtime(Mode::Dark);
        assert!(rt.state.thread.is_none());
        click(&mut rt, "thread-pin-0");
        assert!(rt.state.pins.ids.contains("100000000000000001"));
        assert!(rt.state.thread.is_none());
        click(&mut rt, "thread-pin-0");
        assert!(rt.state.pins.ids.is_empty()); assert!(rt.state.thread.is_none());
    }
}
