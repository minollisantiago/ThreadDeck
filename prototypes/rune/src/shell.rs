//! Native version of the rounded Electron rail, grouped thread browser and dock menus.
use crate::{State, appearance::{self, Dark, Filter, Light, Mode, Palette, Theme}, finder, history_search, identity, open_thread};
use rune::{Align, El, Image, ImageCache, ScrollSpec, Side, TextStyle, Tx, col, el, row, text, text_input};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Copy, PartialEq)]
pub enum Popup { Interface, Profile, Threads, Shortcuts, Desktop, Storage }
pub struct Shell {
    pub popup: Option<Popup>, pub error: Option<String>, icons: HashMap<&'static str, Image>, cache: Option<ImageCache>,
}
impl Shell {
    pub fn new(error: Option<String>) -> Self { Self { popup: None, error, icons: HashMap::new(), cache: None } }
    pub fn load_icons(&mut self, waker: Arc<dyn Fn() + Send + Sync>) {
        let cache = ImageCache::new(waker);
        macro_rules! icon { ($name:literal) => { self.icons.insert($name, cache.load(include_bytes!(concat!("../assets/icons/", $name, ".png")) as &[u8])); }; }
        icon!("Brand"); icon!("PanelLeft"); icon!("MessagesSquare"); icon!("Search"); icon!("SearchCode");
        icon!("Sun"); icon!("Moon"); icon!("Settings"); icon!("UserRound"); icon!("RefreshCw");
        icon!("ChevronDown"); icon!("ChevronRight"); icon!("Hash"); icon!("Ellipsis"); icon!("X"); icon!("Keyboard"); icon!("ExternalLink");
        icon!("Link"); icon!("Check");
        icon!("Hush");
        icon!("HushBody"); icon!("HushPupils");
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
        self.cache = Some(cache);
    }
}
fn font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.55) }
pub fn icon(s: &State, name: &str, size: f32, tint: rune::Color) -> El {
    let base = el().size(size, size).a11y_hidden();
    if let Some(image) = s.shell.icons.get(name) { base.pixels(image.pixels()).pixels_tint(tint) } else { base }
}
fn action(s: &State, key: impl Into<String>, label: impl Into<String>, selected: bool,
    callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme(); let label = label.into();
    el().key(key).role("button").label(label.clone()).focusable(true).min_h(34.0).px(9.0).radius(7.0)
        .fill(if selected { t.row } else { t.surface }).hover(t.hover).focus_ring(2.0, 2.0, t.ink)
        .child(text(label).font(font(11.0)).color(if selected { t.ink } else { t.muted }).wrap())
        .on_press(callback)
}
fn icon_button(s: &State, key: &str, label: &str, name: &str, selected: bool,
    callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    el().key(key).role("button").label(label).focusable(true).size(36.0, 36.0).center().radius(8.0)
        .fill(if selected { appearance::mix(t.accent, t.surface, 0.12) } else { t.surface })
        .hover_fill(t.row).focus_ring(2.0, 2.0, t.ink).child(icon(s, name, 20.0, if selected { t.ink } else { t.muted })).on_press(callback)
}
fn toggle_popup(s: &mut State, popup: Popup, tx: &mut Tx) {
    s.shell.popup = (s.shell.popup != Some(popup)).then_some(popup);
    if s.shell.popup.is_some() { tx.focus("popup-close", true); }
}
pub fn close(s: &mut State, tx: &mut Tx) {
    let trigger = match s.shell.popup { Some(Popup::Profile) => "profile-trigger", Some(Popup::Threads) => "thread-options", _ => "settings-trigger" };
    s.shell.popup = None; tx.focus(trigger, true);
}
pub fn input_key(s: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    if s.startup.configured { let status = s.startup.status(); if !status.ready || status.error.is_some() { return false; } }
    if s.controls.stop_thread.is_some() || s.models.open || s.commands.open || s.project_browser.open || s.rename.open || s.choosing_project || s.schedules.editor.is_some() || s.schedules.confirmation.is_some() { return false; }
    if s.schedules.visible || s.proposals.visible || s.plugins.visible { return false; }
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
pub fn rail(s: &State) -> El {
    let t = s.preferences.theme();
    let profile = el().key("profile-trigger").role("button").label("Profile and preferences").focusable(true)
        .expanded(s.shell.popup == Some(Popup::Profile)).controls("dock-popup").size(36.0, 36.0).padding(3.0).radius(18.0)
        .hover_fill(t.row).focus_ring(2.0, 2.0, t.ink).child(avatar(s, 30.0))
        .on_press(|s: &mut State, tx: &mut Tx| toggle_popup(s, Popup::Profile, tx));
    col().key("workspace-rail").role("navigation").label("Workspace controls").w(64.0).h_full().px(10.0).pt(22.0).pb(18.0).gap(20.0)
        .fill(t.surface).border(1.0, t.rule).radius(14.0).items_center()
        .child(el().h(32.0).center().child(icon(s, "Brand", 25.0, t.ink)))
        .child(icon_button(s, "sidebar-toggle", "Toggle thread sidebar", "PanelLeft", false, |s, _| {
            s.preferences.sidebar_hidden = !s.preferences.sidebar_hidden; s.save_preferences();
        }).expanded(!s.preferences.sidebar_hidden).controls("thread-sidebar"))
        .child(col().gap(14.0).py(14.0).border_sides([1.0, 0.0, 0.0, 0.0], t.rule)
            .child(icon_button(s, "rail-threads", "Threads", "MessagesSquare", !s.catch_up.visible && !s.schedules.visible && !s.proposals.visible && !s.plugins.visible, |s, tx| {
                s.schedules.visible = false;
                s.proposals.visible = false;
                s.plugins.visible = false;
                crate::catch_up::leave(s, tx);
                s.preferences.sidebar_hidden = false; s.finder.clear(); s.save_preferences();
            }))
            .child(icon_button(s, "rail-search", "Search published history", "SearchCode", false, |s, tx| {
                history_search::activate(s, tx);
            }))
            .child(crate::catch_up::trigger(s))
            .child(icon_button(s, "discover-projects", "Discover and register projects", "Folder", false, crate::project_browser::open))
            .child(icon_button(s, "rail-schedules", "Schedules", "Clock3", s.schedules.visible, crate::schedules::open))
            .child(icon_button(s, "rail-proposals", "Proposals", "Lightbulb", s.proposals.visible, crate::proposals::open))
            .child(icon_button(s, "rail-plugins", "Plugins", "Puzzle", s.plugins.visible, crate::plugins::open)))
        .child(el().grow(1.0))
        .child(col().gap(14.0).items_center()
            .child(icon_button(s, "theme-toggle", if s.preferences.mode == Mode::Dark { "Switch to light mode" } else { "Switch to dark mode" },
                if s.preferences.mode == Mode::Dark { "Sun" } else { "Moon" }, false, |s, _| {
                    s.preferences.mode = if s.preferences.mode == Mode::Dark { Mode::Light } else { Mode::Dark }; s.save_preferences();
                }))
            .child(icon_button(s, "settings-trigger", "App controls", "Settings", false, |s, tx| toggle_popup(s, Popup::Interface, tx))
                .expanded(s.shell.popup == Some(Popup::Interface)).controls("dock-popup"))
            .child(profile))
}
fn unread(s: &State, session: &crate::client::Session) -> bool {
    crate::catch_up::unread(s, session)
}
fn status(s: &State, label: &str, state: &str) -> El {
    let (ink, fill) = s.preferences.badge(state);
    let mut pill = row().key(format!("badge-{state}")).gap(6.0).center_y().px(6.0).py(4.0).radius(10.0).fill(fill);
    if state != "unread" { pill = pill.child(el().size(4.0, 4.0).radius(2.0).fill(ink)); }
    pill.child(text(label).font(TextStyle::new(10.0, if state == "unread" { 600.0 } else { 500.0 }).lh(15.5)).color(ink))
}
fn overview(t: Theme, count: usize, name: &str, color: rune::Color) -> El {
    row().min_h(30.0).gap(4.0).px(7.0).center_y().radius(9.0).fill(appearance::mix(color, t.surface, 0.1))
        .child(text(count.to_string()).font(TextStyle::new(13.0, 600.0)).color(t.text))
        .child(text(name).font(font(10.0)).color(color))
}
fn filter_tab(s: &State, filter: Filter, label: &str) -> El {
    let t = s.preferences.theme(); let selected = s.preferences.filter == filter;
    let mut copy = col().h(18.6).child(text(label).font(TextStyle::new(12.0, 400.0).lh(18.6))
        .color(if selected { if s.preferences.mode == Mode::Light { t.ink } else { appearance::mix(t.accent, t.text, 0.75) } } else { t.muted }).group_color(t.text));
    if selected { copy = copy.child(el().key("filter-underline").absolute(0.0, 23.6).w_full().h(2.0).fill(t.accent)); }
    el().key(format!("filter-{label}")).role("button").label(label).checked(selected).focusable(true)
        .h(40.0).px(5.0).pb(2.0).center().hover_group().focus_ring(2.0, 2.0, t.ink).child(copy)
        .on_press(move |s: &mut State| { s.preferences.filter = filter; s.finder.clear(); s.save_preferences(); })
}
fn thread_row(s: &State, project: usize, index: usize, flat: usize, last: bool) -> El {
    let session = &s.projects[project].sessions[index]; let t = s.preferences.theme();
    let selected = s.thread == session.thread_id; let is_unread = unread(s, session);
    let label = match session.status.as_str() { "working" => "Working", "input" => "Input requested", "permission" => "Permission needed", "error" => "Error", _ => "Idle" };
    let session = session.clone();
    let menu_session = session.clone(); let menu_anchor = format!("thread-{flat}");
    let attention = is_unread || ["input", "permission", "error"].contains(&session.status.as_str());
    let marker = el().absolute(0.0, 11.0).size(3.0, 20.0).radius(2.0).fill(if selected { t.accent } else { t.surface.alpha(0.0) });
    let mut flags = row().gap(5.0).center_y();
    if is_unread { flags = flags.child(status(s, "Unread", "unread")); }
    if session.thread_id.as_ref().is_some_and(|id| crate::later::contains(s, id)) { flags = flags.child(status(s, "Later", "idle")); }
    if !is_unread || session.status != "idle" { flags = flags.child(status(s, label, &session.status)); }
    let body = row().w_full().h(42.0).gap(6.0).center_y().px(6.0)
        .child(col().grow(1.0).min_w(0.0).pl(6.0).pr(58.0)
            .child(text(session.title.clone()).key(format!("thread-title-{flat}")).font(TextStyle::new(12.0, if attention { 600.0 } else { 400.0 }).lh(19.8))
                .color(if attention { appearance::mix(t.text, t.ground, 0.82) } else { appearance::mix(t.muted, t.ground, 0.86) })
                .group_color(t.text).w_full().truncate()))
        .child(flags).child(el().w(22.0));
    let connector = t.subtle.alpha(0.4);
    let mut branch = el().w(20.0).h(42.0).child(el().absolute(-2.0, 0.0).size(22.0, 21.0)
        .border_sides([0.0, 0.0, 2.0, 2.0], connector).corners([0.0, 0.0, 0.0, 5.0]));
    if !last { branch = branch.child(el().absolute(-2.0, 21.0).size(2.0, 21.0).fill(connector)); }
    row().w_full().min_h(42.0)
        .child(branch)
        .child(el().key(format!("thread-{flat}")).role("button").label(format!("Open conversation {} · {label}{}", session.title, if is_unread { " · Unread response" } else { "" }))
            .focusable(true).focus_ring(2.0, 3.0, t.ink).hover_group().grow(1.0).min_w(0.0).radius(7.0)
            .fill(if selected { t.row } else { t.surface }).child(body).child(marker)
            .on_secondary_press_local_handler(rune::PointerHandler::new(move |s: &mut State, _, tx| crate::thread_windows::menu(s, menu_session.clone(), menu_anchor.clone(), tx)))
            .on_press(move |s: &mut State, tx: &mut Tx| { open_thread(s, session.clone(), tx); s.project = project; }))
}
pub fn browser(s: &State) -> El {
    let t = s.preferences.theme();
    let working = s.projects.iter().flat_map(|p| &p.sessions).filter(|x| x.status == "working").count();
    let attention = s.projects.iter().flat_map(|p| &p.sessions).filter(|x| ["input", "permission", "error"].contains(&x.status.as_str()) || unread(s, x)).count();
    let active_projects = s.projects.iter().filter(|p| p.sessions.iter().any(|x| x.status != "idle" || unread(s, x) || x.thread_id == s.thread || x.thread_id.as_ref().is_some_and(|id| s.pins.ids.contains(id)))).count();
    let mut list = col().w_full(); let mut flat = 0; let mut shown = 0; let mut group_count = 0;
    if s.finder.active {
        list = finder_results(s);
    } else {
        let groups: Vec<(String, Vec<(usize, usize, usize)>)> = if s.preferences.state_groups {
            ["Working", "Attention", "Idle"].into_iter().map(|label| {
                let rows = s.projects.iter().enumerate().flat_map(|(p, project)| project.sessions.iter().enumerate().map(move |(i, _)| (p, i)))
                    .enumerate().filter_map(|(f, (p, i))| {
                        let session = &s.projects[p].sessions[i];
                        let group = if session.status == "working" { "Working" } else if session.status != "idle" || unread(s, session) { "Attention" } else { "Idle" };
                        (group == label && visible(s, session)).then_some((p, i, f))
                    }).collect();
                (label.into(), rows)
            }).collect()
        } else {
            s.projects.iter().enumerate().map(|(p, project)| {
                let rows = project.sessions.iter().enumerate().filter_map(|(i, session)| {
                    let f = flat; flat += 1; visible(s, session).then_some((p, i, f))
                }).collect(); (project.name.clone(), rows)
            }).collect()
        };
        for (name, rows) in groups {
            if rows.is_empty() { continue; } shown += rows.len(); group_count += 1;
            let collapsed = s.preferences.collapsed.contains(&name); let key = name.clone();
            let project_index = rows[0].0; let project_anchor = format!("collapse-{name}");
            let mut group = col().key(format!("group-{name}")).w_full().px(1.0).pb(16.0).radius(15.0)
                .border(if s.preferences.mode == Mode::Light || s.preferences.dark != Dark::Original { 1.0 } else { 0.0 }, t.rule)
                .child(row().key(format!("collapse-{name}")).role("button").label(format!("{} {name}", if collapsed { "Expand" } else { "Collapse" }))
                    .expanded(!collapsed).controls(format!("rows-{name}")).focusable(true).focus_ring(2.0, 1.0, t.ink).w_full().min_h(54.0).gap(7.0).px(14.0).center_y().radius(7.0)
                    .child(icon(s, if collapsed { "ChevronRight" } else { "ChevronDown" }, 14.0, t.subtle))
                    .child(icon(s, "Hash", 18.0, t.subtle))
                    .child(text(name.clone()).font(TextStyle::new(13.0, 600.0).lh(20.15)).color(t.text).grow(1.0).min_w(0.0).truncate())
                    .child(el().px(7.0).py(2.0).radius(10.0).fill(s.preferences.badge("idle").1)
                        .child(text(format!("{} {}", rows.len(), if rows.len() == 1 { "session" } else { "sessions" })).font(TextStyle::new(11.0, 400.0).lh(20.0)).color(if s.preferences.mode == Mode::Light { t.muted } else { t.subtle })))
                    .child(if !collapsed { el().absolute(42.0, 39.0).size(2.0, 15.0).fill(t.subtle.alpha(0.4)) } else { el() })
                    .on_secondary_press_local_handler(rune::PointerHandler::new(move |s: &mut State, _, tx| { if !s.preferences.state_groups { crate::read_actions::project_menu(s, project_index, project_anchor.clone(), tx); } }))
                    .on_press(move |s: &mut State| { if !s.preferences.collapsed.remove(&key) { s.preferences.collapsed.insert(key.clone()); } s.save_preferences(); }));
            if !collapsed {
                let mut children = col().key(format!("rows-{name}")).w_full().pl(44.0).pr(14.0);
                let count = rows.len();
                for (n, (p, i, f)) in rows.into_iter().enumerate() { children = children.child(thread_row(s, p, i, f, n + 1 == count)); }
                group = group.child(children);
            }
            list = list.child(group);
        }
        if shown == 0 { list = list.child(text("No matching sessions\nChoose All to see idle threads.").font(font(12.0)).color(t.muted).w_full().wrap().padding(24.0)); }
    }
    let search_input = text_input(&s.finder.query, font(13.0)).key("thread-search").label("Search projects or sessions").role("combobox").single_line()
        .expanded(s.finder.active).controls(if s.finder.active { "finder-results" } else { "" })
        .active_descendant(if s.finder.active && (if s.finder.mode == finder::Mode::History { !s.search.hits().is_empty() } else { !s.finder.hits.is_empty() }) {
            format!("finder-hit-{}", s.finder.selected)
        } else { String::new() })
        .placeholder(if s.finder.mode == finder::Mode::History { "Search published messages…" } else { "Search projects or sessions…" }, t.muted)
        .color(t.text).w_full().h(40.0).py(8.0).pl(38.0).pr(35.0).radius(8.0).fill(t.surface)
        .border(1.0, if s.preferences.dark == Dark::Original && s.preferences.mode == Mode::Dark { appearance::mix(t.muted, t.surface, 0.25) } else { t.rule }).focus_ring(2.0, 1.0, t.ink)
        .on_edit(|s: &mut State| &mut s.finder.query)
        .on_input_change(|s: &mut State, _: &mut Tx| { s.finder.active = true; s.finder.selected = 0; if s.finder.mode == finder::Mode::History { s.search.invalidate(); } else { s.finder.rank(); } })
        .on_input_key(finder::input_key).on_submit(|s: &mut State, tx: &mut Tx| { if s.finder.active { finder::open(s, s.finder.selected, tx); } });
    let search = el().w_full().h(40.0).child(search_input)
        .child(icon(s, "Search", 15.0, t.subtle).absolute(13.0, 13.0))
        .child(el().absolute(365.0, 10.0).size(19.0, 20.6).radius(4.0).border(1.0, t.rule).center().a11y_hidden()
            .child(text("/").font(font(12.0)).color(t.subtle)));
    let mut tabs = row().gap(8.0).w_full();
    for (filter, label) in [(Filter::Active, "Active"), (Filter::All, "All"), (Filter::Working, "Working"), (Filter::Attention, "Attention"), (Filter::Recent, "Recent"), (Filter::Later, "Later")] {
        tabs = tabs.child(filter_tab(s, filter, label));
    }
    let caption = if s.finder.active { if s.finder.mode == finder::Mode::History { "HISTORY" } else { "SEARCH RESULTS" } } else if s.preferences.state_groups { "STATES" } else { "PROJECTS" };
    col().key("thread-sidebar").role("navigation").label("Conversations").w(430.0).h_full().px(17.0).pt(23.0).radius(14.0).fill(t.surface).border(1.0, t.rule)
        .child(text("Threads").font(TextStyle::new(20.0, 600.0).lh(25.0)).color(t.text))
        .child(el().h(24.0))
        .child(row().w_full().h(30.0).gap(6.0).center_y()
            .child(overview(t, working, "working", t.working)).child(overview(t, attention, "attention", t.warning)).child(overview(t, active_projects, "active", t.ink))
            .child(el().grow(1.0)).child(icon_button(s, "search-titles", "Find thread · Ctrl+K", "Search", false, finder::activate).size(30.0, 30.0))
            .child(icon_button(s, "search-history", "Search history · Ctrl+Shift+K", "SearchCode", false, history_search::activate).size(30.0, 30.0)))
        .child(el().h(16.0)).child(search).child(el().h(8.0)).child(tabs.h(40.0)).child(el().h(18.0))
        .child(row().w_full().h(30.0).center_y().child(text(format!("{caption}  {group_count:02}")).font(font(10.0)).color(t.subtle).grow(1.0))
            .child(icon_button(s, "new-conversation", "New conversation · choose project · Ctrl+Shift+N uses current project", "Plus", false, crate::project_create::choose).size(30.0, 30.0).disabled(s.demo || s.projects.iter().all(|p| !crate::identity::valid_id(&p.id))))
            .child(icon_button(s, "thread-options", "Thread list options", "Ellipsis", false, |s, tx| toggle_popup(s, Popup::Threads, tx)).size(30.0, 30.0)))
        .child(el().h(10.0))
        .child(if let Some(error) = &s.later.borrow().error { text(error).key("later-error").role("alert").font(font(11.0)).color(t.danger).w_full().wrap() } else { el() })
        .child(if let Some(error) = &s.manual_unread.borrow().error { text(error).key("manual-unread-error").role("alert").font(font(11.0)).color(t.danger).w_full().wrap() } else { el() })
        .child(list.grow(1.0).min_h(0.0).scroll(ScrollSpec::default()))
        .child(row().w_full().min_h(52.0).center_y()
            .child(action(s, "bottom-finder", "Find conversation  Ctrl+K", false, finder::activate)))
}
fn visible(s: &State, session: &crate::client::Session) -> bool {
    session.thread_id.is_some() && match s.preferences.filter {
        Filter::All => true,
        Filter::Later => session.thread_id.as_ref().is_some_and(|id| crate::later::contains(s, id)),
        Filter::Active => session.status != "idle" || unread(s, session) || s.thread == session.thread_id || session.thread_id.as_ref().is_some_and(|id| s.pins.ids.contains(id)),
        Filter::Attention => ["input", "permission", "error"].contains(&session.status.as_str()) || unread(s, session),
        Filter::Working => session.status == "working",
        Filter::Recent => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).is_ok_and(|now|
            now.as_millis().saturating_sub(session.updated_at as u128) < 24 * 60 * 60 * 1000),
    }
}
fn finder_results(s: &State) -> El {
    let t = s.preferences.theme(); let mut list = col().key("finder-results").role("listbox").label("Matching conversations").w_full().gap(6.0);
    let rows: Vec<(String, String, String)> = if s.finder.mode == finder::Mode::History {
        s.search.hits().iter().map(|h| (h.title.clone(), h.project.clone(), h.excerpt.clone())).collect()
    } else {
        s.finder.hits.iter().filter_map(|h| { let p = s.projects.get(h.project)?; let session = p.sessions.get(h.session)?; Some((session.title.clone(), p.name.clone(), session.status.clone())) }).collect()
    };
    for (i, (title, project, excerpt)) in rows.iter().enumerate() {
        let selected = s.finder.selected == i;
        let mut option = col().key(format!("finder-hit-{i}")).role("option").label(format!("{title} · {project} · {excerpt}")).a11y_selected(selected)
            .focusable(true).focus_ring(2.0, 1.0, t.ink).w_full().padding(12.0).gap(7.0).radius(8.0).fill(if selected { t.row } else { t.surface }).hover(t.row)
            .child(text(title.clone()).font(font(12.0)).color(if selected { t.ink } else { t.text }).w_full().wrap())
            .child(text(project.clone()).font(font(10.0)).color(t.muted).w_full().wrap());
        if selected { option = option.child(text(excerpt.clone()).font(font(11.0)).color(t.muted).w_full().wrap()); }
        list = list.child(option.on_press(move |s: &mut State, tx: &mut Tx| finder::open(s, i, tx)));
    }
    let status = if s.finder.mode == finder::Mode::History {
        if s.search.loading { "Searching history…".into() } else if let Some(e) = &s.search.error { e.clone() }
        else { format!("{} results · {} indexed{}", rows.len(), s.search.data.as_ref().map_or(0, |d| d.indexed),
            if s.search.data.as_ref().is_some_and(|d| d.indexing) { " · indexing…" } else { "" }) }
    } else { format!("{} matches · all projects", s.finder.total) };
    list = list.child(text(status).key("finder-count").role("status").font(font(10.0)).color(t.subtle).w_full().wrap());
    if rows.is_empty() { list = list.child(text("No matching conversations. Try fewer words.").key("finder-empty").font(font(11.0)).color(t.muted).w_full().wrap()); }
    list.child(action(s, "finder-clear", "Clear search", false, |s, tx| { s.finder.clear(); tx.focus("thread-search", true); }))
}
fn avatar(s: &State, size: f32) -> El {
    let t = s.preferences.theme(); let base = el().size(size, size).radius(size / 2.0).clip_rounded(size / 2.0).fill(appearance::mix(t.accent, t.surface, 0.22)).center();
    if let Some(image) = s.identity.avatar.as_ref().filter(|image| image.size().is_some() && image.error().is_none()) { base.key("discord-avatar").pixels_fit(image.pixels(), rune::SurfaceFit::Fill) }
    else if let Some(profile) = &s.identity.profile {
        let initials: String = profile.display_name.split_whitespace().take(2).filter_map(|word| word.chars().next()).flat_map(char::to_uppercase).collect();
        base.child(text(initials).font(TextStyle::new(if size <= 30.0 { 12.0 } else { 17.0 }, 600.0)).color(t.ink))
    } else { base.child(icon(s, "UserRound", if size <= 30.0 { 17.0 } else { 23.0 }, t.ink)) }
}

pub fn popup(s: &State) -> El {
    let Some(popup) = s.shell.popup else { return el(); }; let t = s.preferences.theme();
    let (title, trigger) = match popup { Popup::Interface => ("Interface & preferences", "settings-trigger"), Popup::Profile => ("Profile and preferences", "profile-trigger"), Popup::Threads => ("Thread list options", "thread-options"), Popup::Shortcuts => ("Keyboard shortcuts", "settings-trigger"), Popup::Desktop => ("Desktop notifications", "settings-trigger"), Popup::Storage => ("Upload storage", "settings-trigger") };
    let mut body = col().w_full().gap(12.0).padding(18.0);
    match popup {
        Popup::Interface => {
            body = body.child(label(t, "INTERFACE")).child(row().gap(6.0)
                .child(action(s, "mode-dark", "Dark", s.preferences.mode == Mode::Dark, |s, _| { s.preferences.mode = Mode::Dark; s.save_preferences(); }))
                .child(action(s, "mode-light", "Light", s.preferences.mode == Mode::Light, |s, _| { s.preferences.mode = Mode::Light; s.save_preferences(); })));
            let mut swatches = row().gap(7.0).role("group").label("Accent color");
            for (palette, name) in [(Palette::Pink, "pink"), (Palette::Lavender, "lavender"), (Palette::Blue, "blue"), (Palette::Green, "green"), (Palette::Peach, "peach")] {
                swatches = swatches.child(el().key(format!("palette-{name}")).role("button").label(format!("{name} accent")).checked(s.preferences.palette == palette)
                    .focusable(true).size(23.0, 23.0).radius(6.0).fill(palette.color()).center().focus_ring(2.0, 2.0, t.ink)
                    .border(if s.preferences.palette == palette { 2.0 } else { 0.0 }, t.text)
                    .child(text(if s.preferences.palette == palette { "✓" } else { "" }).font(font(13.0)).color(appearance::hex("#261c2a")))
                    .on_press(move |s: &mut State| { s.preferences.palette = palette; s.save_preferences(); }));
            }
            body = body.child(label(t, "Accent color")).child(swatches).child(label(t, "Background"));
            let mut backgrounds = row().gap(7.0);
            if s.preferences.mode == Mode::Dark {
                for (value, name) in [(Dark::Original, "Original"), (Dark::Charcoal, "Charcoal"), (Dark::Midnight, "Midnight"), (Dark::Graphite, "Graphite")] {
                    let preview = appearance::Preferences { dark: value, ..Default::default() }.theme();
                    backgrounds = backgrounds.child(background(s, name, preview, s.preferences.dark == value, move |s, _| { s.preferences.dark = value; s.save_preferences(); }));
                }
            } else {
                for (value, name) in [(Light::Original, "Original"), (Light::Porcelain, "Porcelain"), (Light::Paper, "Paper"), (Light::Slate, "Slate")] {
                    let preview = appearance::Preferences { mode: Mode::Light, light: value, ..Default::default() }.theme();
                    backgrounds = backgrounds.child(background(s, name, preview, s.preferences.light == value, move |s, _| { s.preferences.light = value; s.save_preferences(); }));
                }
            }
            body = body.child(backgrounds).child(label(t, "NATIVE CLIENT"))
                .child(action(s, "diagnostics-toggle", if s.preferences.diagnostics { "Hide renderer diagnostics" } else { "Show renderer diagnostics" }, s.preferences.diagnostics, |s, _| { s.preferences.diagnostics = !s.preferences.diagnostics; s.save_preferences(); }))
                .child(action(s, "shortcuts-open", "Keyboard shortcuts", false, |s, tx| { s.shell.popup = Some(Popup::Shortcuts); tx.focus("popup-close", true); }))
                .child(action(s, "replay-mode", "Streaming replay", false, |s, tx| { close(s, tx); crate::show_replay(s); }))
                .child(action(s, "refresh", "Refresh projects", false, |s, _| crate::refresh(s)))
                .child(if !s.demo { action(s, "upload-storage-open", "Upload storage", false, crate::upload_storage::open) } else { el() })
                .child(if cfg!(windows) && !s.demo { action(s, "desktop-settings-open", "Desktop notifications", false, |s, tx| { s.shell.popup = Some(Popup::Desktop); tx.focus("popup-close", true); }) } else { el() })
                .child(text("Preferences apply only to Rune. Electron notifications, plugins and window settings are not changed.").font(font(10.0)).color(t.subtle).w_full().wrap());
        }
        Popup::Profile => {
            let name = s.identity.profile.as_ref().map_or("Local operator", |p| p.display_name.as_str());
            let username = s.identity.profile.as_ref().map_or("Your space, on this machine".into(), |p| format!("@{}", p.username));
            body = body.child(row().gap(12.0).center_y().child(avatar(s, 46.0)).child(col().gap(4.0).grow(1.0).min_w(0.0)
                .child(text(name).font(TextStyle::new(14.0, 600.0)).color(t.text).w_full().wrap())
                .child(text(username).font(font(11.0)).color(t.muted).w_full().wrap())))
                .child(label(t, "IDENTITY")).child(text("Discord user ID").font(font(11.0)).color(t.text))
                .child(text_input(&s.identity.input, font(11.0)).key("profile-id").label("Discord user ID · 17 to 20 digits").single_line()
                    .invalid(s.identity.error.as_ref().is_some_and(|e| e.starts_with("Enter a Discord user ID")))
                    .described_by(if s.identity.error.is_some() { "identity-error" } else { "" })
                    .placeholder("Your Discord user ID", t.subtle).color(t.text).w_full().h(38.0).padding(9.0).radius(7.0).fill(t.ground).border(1.0, t.rule).focus_ring(2.0, 1.0, t.ink)
                    .on_edit(|s: &mut State| &mut s.identity.input).on_submit(|s: &mut State, _: &mut Tx| identity::connect(s)))
                .child(action(s, "profile-load", if s.identity.loading { "Loading…" } else { "Load profile" }, false, |s, _| identity::connect(s)).disabled(s.identity.loading))
                .child(row().gap(7.0)
                    .child(action(s, "profile-refresh", "Refresh name & avatar", false, |s, _| identity::request(s, s.preferences.profile.clone())))
                    .child(action(s, "profile-local", "Use local profile", false, |s, _| identity::request(s, "local".into()))))
                .child(text("Display identity only—not message authorship. Find your ID in Discord with Developer Mode enabled.").font(font(10.0)).color(t.subtle).w_full().wrap());
            if let Some(profile) = &s.identity.profile {
                if identity::valid_id(&profile.id) {
                    let url = format!("https://discord.com/users/{}", profile.id);
                    body = body.child(action(s, "discord-profile", "View Discord profile ↗", false, move |s, tx| { if let Err(e) = tx.open_url_redacted(&url) { s.identity.error = Some(e.to_string()); } }));
                }
            }
            if let Some(error) = &s.identity.error { body = body.child(text(error.clone()).key("identity-error").role("alert").font(font(11.0)).color(t.danger).w_full().wrap()); }
            body = body.child(label(t, "BACKEND")).child(text(if s.demo { "Offline fixture · no network requests" } else { "Local backend · connection status, not Discord presence" }).font(font(10.0)).color(t.muted).w_full().wrap());
        }
        Popup::Threads => {
            body = body.child(label(t, "GROUP BY"))
                .child(action(s, "group-project", "Project", !s.preferences.state_groups, |s, _| { s.preferences.state_groups = false; s.save_preferences(); }))
                .child(action(s, "group-state", "State", s.preferences.state_groups, |s, _| { s.preferences.state_groups = true; s.save_preferences(); }))
                .child(action(s, "collapse-all", "Collapse all projects", false, |s, _| { s.preferences.collapsed.extend(s.projects.iter().map(|p| p.name.clone())); s.preferences.collapsed.extend(["Working".into(), "Attention".into(), "Idle".into()]); s.save_preferences(); }))
                .child(action(s, "expand-all", "Expand all projects", false, |s, _| { s.preferences.collapsed.clear(); s.save_preferences(); }))
                .child(action(s, "mark-all-read", "Mark all responses read", false, |s, _| crate::read_actions::all(s)));
        }
        Popup::Desktop => { body = body.child(crate::desktop::settings(s)); }
        Popup::Storage => { body = body.child(crate::upload_storage::view(s)); }
        Popup::Shortcuts => {
            for (key, description) in [("Ctrl+K", "Find a thread"), ("Ctrl+Shift+K", "Search published history"), ("↑ / ↓ · Enter", "Choose / open search result"), ("Escape", "Close menu / clear search"), ("Enter", "Newline in message draft"), ("Ctrl+Enter", "Send message"), ("Ctrl+Shift+Enter", "Queue message")] {
                body = body.child(row().w_full().gap(14.0).child(text(key).font(font(11.0)).color(t.ink).w(145.0)).child(text(description).font(font(11.0)).color(t.muted).grow(1.0).min_w(0.0).wrap()));
            }
        }
    }
    if let Some(error) = &s.shell.error { body = body.child(text(error.clone()).role("alert").font(font(10.0)).color(t.danger).w_full().wrap()); }
    col().key("dock-popup").role("dialog").label(title).w(if popup == Popup::Profile { 360.0 } else { 380.0 }).max_h(610.0).fill(t.surface).border(1.0, appearance::mix(t.muted, t.surface, 0.25)).radius(15.0)
        .anchored_fit(trigger, if popup == Popup::Threads { Side::Bottom } else { Side::Right }, Align::End, 12.0)
        .focus_return(trigger).modal_tx(true, close)
        .child(row().w_full().padding(14.0).center_y().gap(8.0)
            .child(text(title).font(TextStyle::new(13.0, 500.0)).color(t.text).grow(1.0).min_w(0.0).wrap())
            .child(icon_button(s, "popup-close", "Close menu", "X", false, close)))
        .child(body.min_h(0.0).scroll(ScrollSpec::default()))
}
fn label(t: Theme, value: &str) -> El { text(value).font(font(10.0)).color(t.subtle).w_full().wrap() }

fn background(s: &State, name: &str, preview: Theme, selected: bool, change: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    el().key(format!("background-{name}")).role("button").label(format!("{name} theme")).checked(selected).focusable(true)
        .size(23.0, 23.0).radius(6.0).clip_rounded(6.0).center().focus_ring(2.0, 2.0, t.ink)
        .linear_gradient(135.0_f32.to_radians(), [(0.0, preview.ground), (0.5, preview.ground), (0.5, preview.surface), (1.0, preview.surface)])
        .border(if selected { 2.0 } else { 1.0 }, if selected { t.text } else { t.rule })
        .child(text(if selected { "✓" } else { "" }).font(font(13.0)).color(t.text)).on_press(change)
}
