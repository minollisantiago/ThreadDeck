//! Presentation for the existing schedule model and guarded commands. Rendering,
//! filtering and selecting never execute a routine or its pre-run command.
use crate::{State, appearance, schedules::{self, Schedule}, shell};
use rune::{El, ScrollSpec, TextStyle, Tx, col, el, row, text, text_input};

fn font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.55) }
fn copy(s: &State, value: impl Into<String>, size: f32) -> El { text(value.into()).selectable(true).font(font(size)).color(s.preferences.theme().text).w_full().wrap() }
fn heading(s: &State, label: &str) -> El { text(label).font(TextStyle::new(12.0, 500.0).lh(18.6)).color(s.preferences.theme().text) }
pub fn input_key(_: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    if !event.mods.cmd && !event.mods.alt && matches!(&event.key, rune::Key::Text(value) if value == "/") { tx.focus("schedule-search", true); return true; }
    false
}
fn filter(s: &State, key: &'static str, label: &str) -> El {
    let t = s.preferences.theme(); let active = s.schedules.filter == key;
    let ink = if active { if s.preferences.mode == appearance::Mode::Light { t.ink } else { appearance::mix(t.accent, t.text, 0.75) } } else { t.muted };
    let mut label = col().h(18.6).child(text(label).font(font(12.0)).color(ink).group_color(t.text));
    if active { label = label.child(el().key("schedule-filter-underline").absolute(0.0, 23.6).w_full().h(2.0).fill(t.accent)); }
    el().key(format!("schedule-filter-{key}")).role("button").label(match key { "cron" => "Recurring", "at" => "One-time", _ => "All" })
        .checked(active).focusable(true).h(40.0).px(5.0).pb(2.0).center().hover_group().focus_ring(2.0, 2.0, t.ink).child(label)
        .on_press(move |s: &mut State| s.schedules.filter = key)
}
fn local_when(task: &Schedule) -> String {
    if task.status == "running" { return "Dispatching".into(); }
    if task.status == "failed" { return "Failed · not scheduled".into(); }
    let Ok(date) = chrono::DateTime::parse_from_rfc3339(&task.next_run_at) else { return "Time unavailable".into(); };
    let date = date.with_timezone(&chrono::Local); let abbreviation = date.format("%Z").to_string();
    let zone = if abbreviation.starts_with(['-', '+']) {
        let seconds = date.offset().local_minus_utc(); let sign = if seconds < 0 { '-' } else { '+' }; let minutes = seconds.unsigned_abs() / 60;
        format!("GMT{sign}{}{}", minutes / 60, if minutes % 60 == 0 { String::new() } else { format!(":{:02}", minutes % 60) })
    } else { abbreviation };
    format!("{} {zone}", crate::regional::schedule(date.naive_local(), false))
}
fn menu(s: &mut State, task: Schedule, tx: &mut Tx) {
    let enabled = schedules::writable(s) && !s.schedules.ops.locked() && s.controls.supports("schedule-names-v1")
        && s.schedules.data.as_ref().is_some_and(|d| d.names_supported) && task.editable && task.prompt.is_some();
    let popup = rune::PopupMenu::new().item(rune::PopupItem::new("rename-schedule", "Rename…").enabled(enabled));
    tx.popup_menu(popup, format!("schedule-{}", task.id), move |s: &mut State, picked, tx| {
        if picked != Some("rename-schedule") || !schedules::writable(s) || s.schedules.ops.locked() { return; }
        if s.schedules.data.as_ref().and_then(|d| d.schedules.iter().find(|t| t.id == task.id)).is_none_or(|t| t.revision != task.revision) {
            s.schedules.ops.error = Some("Schedule changed while its menu was open. Refresh before renaming; nothing was submitted.".into()); return;
        }
        schedules::select(s, task.id, tx); crate::schedule_editor::edit(s, tx);
        if s.schedules.editor.is_some() { tx.focus("schedule-edit-name", true); }
    });
}
fn task_row(s: &State, task: &Schedule, last: bool) -> El {
    let t = s.preferences.theme(); let cards = s.preferences.light_cards(); let light = s.preferences.mode == appearance::Mode::Light;
    let id = task.id; let selected = s.schedules.selected == Some(id); let title = task.title(); let context = task.clone();
    let connector = t.subtle.alpha(0.4);
    let mut branch = el().key(format!("schedule-branch-{id}")).w(20.0).h(61.0).instant_changes().instant_entrances().transition(rune::Transition::none())
        .child(el().key(format!("schedule-elbow-{id}")).absolute(-2.0, 0.0).size(22.0, 30.5).frame_motion(rune::Anim::INSTANT).transition(rune::Transition::none())
            .border_sides([0.0, 0.0, 2.0, 2.0], connector).corners([0.0, 0.0, 0.0, 5.0]));
    if !last { branch = branch.child(el().absolute(-2.0, 30.5).size(2.0, 30.5).fill(connector)); }
    let kind = if task.last_error.is_some() { "Dispatch error" } else if task.kind == "at" { "One-time" } else { "Recurring" };
    let body = row().key(format!("schedule-{id}")).role("button").label(format!("{} · {} · {kind}", title, local_when(task))).help(task.prompt.as_deref().unwrap_or(&task.preview))
        .focusable(true).focus_ring(2.0, 2.0, t.ink).grow(1.0).min_w(0.0).h(61.0).gap(8.0).center_y()
        .child(col().grow(1.0).min_w(0.0).pl(6.0).gap(4.0)
            .child(text(&title).key(format!("schedule-row-title-{id}")).font(TextStyle::new(12.0, 400.0).lh(19.8)).color(if selected && light { t.text } else { appearance::mix(t.muted, t.ground, 0.86) }).group_color(t.text).w_full().truncate())
            .child(row().w_full().gap(5.0).center_y().child(shell::icon(s, "Clock3", 10.0, t.subtle))
                .child(text(local_when(task)).font(font(9.0)).color(t.subtle).grow(1.0).min_w(0.0).truncate())))
        .child(el().w(18.0).center().role("img").label(kind).help(task.last_error.as_deref().unwrap_or(kind))
            .child(shell::icon(s, if task.last_error.is_some() { "CircleAlert" } else { "Clock3" }, if task.last_error.is_some() { 13.0 } else { 12.0 }, if task.last_error.is_some() { t.warning } else { t.subtle })))
        .on_secondary_press_local_handler(rune::PointerHandler::new(move |s: &mut State, _, tx| menu(s, context.clone(), tx)))
        .on_press(move |s: &mut State, tx: &mut Tx| schedules::select(s, id, tx));
    row().key(format!("schedule-tree-row-{id}")).w_full().h(61.0).child(branch)
        .child(row().key(format!("schedule-row-surface-{id}")).grow(1.0).min_w(0.0).h(61.0).px(6.0).gap(8.0).center_y().hover_group().radius(7.0)
            .fill(if selected { if light { cards.selection } else { t.row } } else { t.surface }).border(if selected && light { 1.0 } else { 0.0 }, cards.neutral_edge)
            .child(body)
            .child(el().key(format!("schedule-row-run-{id}")).role("button").label(format!("Run {title} now")).help("Run schedule now").focusable(true).size(24.0, 26.0).center().radius(5.0)
                .hover_fill(t.row).focus_ring(2.0, 2.0, t.ink).child(shell::icon(s, "Play", 13.0, t.subtle))
                .on_press(move |s: &mut State, tx: &mut Tx| { schedules::select(s, id, tx); schedules::confirm(s, "run", tx); })
                .disabled(!schedules::writable(s) || s.schedules.ops.locked() || !task.editable))
            .child(el().absolute(0.0, 20.5).size(3.0, 20.0).radius(2.0).fill(if selected { if light { cards.selection_ink } else { t.accent } } else { rune::Color::TRANSPARENT }).a11y_hidden()))
}
fn error(s: &State, key: &str, title: &str, message: &str) -> El {
    let t = s.preferences.theme();
    row().key(key).role("alert").w_full().padding(18.0).gap(13.0).radius(8.0).fill(t.warning.alpha(0.06)).border(1.0, t.warning.alpha(0.2))
        .child(shell::icon(s, "CircleAlert", 17.0, t.warning))
        .child(col().grow(1.0).min_w(0.0).gap(7.0).child(text(title).font(TextStyle::new(11.0, 500.0)).color(t.warning))
            .child(text(message).font(TextStyle::new(11.0, 400.0).lh(19.8)).color(t.muted).w_full().wrap()))
}
pub fn sidebar(s: &State) -> El {
    let t = s.preferences.theme(); let w = &s.schedules; let cards = s.preferences.light_cards(); let light = s.preferences.mode == appearance::Mode::Light;
    let known: Vec<_> = w.data.as_ref().map_or_else(Vec::new, |d| d.schedules.iter().filter(|t| s.projects.iter().any(|p| p.id == t.project_id)).collect());
    let planned = w.data.as_ref().map(|_| known.iter().filter(|t| t.status == "planned").count());
    let errors = w.data.as_ref().map(|_| known.iter().filter(|t| t.last_error.is_some()).count());
    let disabled = !schedules::writable(s) || w.ops.locked();
    let mut groups = col().key("schedule-list").role("group").label("Schedules by project").w_full().gap(12.0).pb(16.0); let mut group_count = 0;
    if let Some(data) = &w.data {
        let query = w.query.text.trim().to_lowercase(); let mut projects: Vec<_> = s.projects.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
        for task in &data.schedules { if !projects.iter().any(|(id, _)| id == &task.project_id) { projects.push((task.project_id.clone(), format!("Unregistered project {}", task.project_id))); } }
        for (id, name) in projects {
            let tasks: Vec<_> = data.schedules.iter().filter(|task| task.project_id == id && schedules::shown(task, &name, &query, w.filter)).collect();
            if tasks.is_empty() { continue; } group_count += 1;
            let collapsed = w.collapsed.contains(&id); let target = id.clone(); let project = id.clone();
            let total = format!("{} {}", tasks.len(), if tasks.len() == 1 { "schedule" } else { "schedules" });
            let header = row().w_full().px(14.0).py(14.0).gap(7.0).center_y()
                .child(row().key(format!("schedule-group-{id}")).role("button").label(format!("Toggle schedules for {name}")).expanded(!collapsed).controls(format!("schedule-rows-{id}"))
                    .focusable(true).focus_ring(2.0, 1.0, t.ink).grow(1.0).min_w(0.0).gap(7.0).center_y()
                    .child(shell::icon(s, if collapsed { "ChevronRight" } else { "ChevronDown" }, 14.0, t.subtle)).child(shell::icon(s, "Hash", 18.0, t.subtle))
                    .child(text(&name).font(TextStyle::new(14.0, 600.0).lh(21.7)).color(t.text).grow(1.0).min_w(0.0).self_start().truncate())
                    .child(el().min_w(total.len() as f32 * 7.0 + 14.0).px(7.0).py(2.0).radius(10.0).center().fill(if light { cards.neutral } else { t.row }).border(if light { 1.0 } else { 0.0 }, cards.neutral_edge)
                        .child(text(total).font(TextStyle::new(11.0, 400.0).lh(20.0)).color(if light { cards.neutral_ink } else { t.subtle })))
                    .on_press(move |s: &mut State| { if !s.schedules.collapsed.remove(&target) { s.schedules.collapsed.insert(target.clone()); } }))
                .child(shell::sidebar_tool(s, &format!("schedule-project-add-{id}"), &format!("Add schedule in {name}"), "Plus", false, move |s, tx| crate::schedule_editor::create_for(s, &project, tx))
                    .size(23.0, 23.0).disabled(disabled || !s.projects.iter().any(|p| p.id == id)));
            let mut group = col().key(format!("schedule-project-{id}")).w_full().padding(if light { 1.0 } else { 0.0 }).radius(15.0).border(if light { 1.0 } else { 0.0 }, cards.edge).child(header);
            if !collapsed {
                let mut rows = col().key(format!("schedule-rows-{id}")).w_full().pl(44.0).pr(14.0).pb(16.0);
                for (index, task) in tasks.iter().enumerate() { rows = rows.child(task_row(s, task, index + 1 == tasks.len())); }
                group = group.child(rows);
            }
            groups = groups.child(group);
        }
    }
    if group_count == 0 {
        groups = groups.child(text(if w.busy && w.data.is_none() { "Loading schedules…" } else if s.projects.is_empty() { "Register a project to manage its schedules." } else if w.data.is_none() { "Schedules unavailable." } else if !w.query.text.is_empty() || w.filter != "all" { "No matching schedules." } else { "No schedules yet. Use New schedule to add one." })
            .key("schedule-sidebar-empty").role("status").font(font(13.0)).color(t.subtle).w_full().px(25.0).py(16.0).wrap());
    }
    let search = el().w_full().h(40.0).child(text_input(&w.query, font(13.0)).key("schedule-search").label("Search projects or schedules").placeholder("Search projects or schedules…", t.muted)
        .single_line().w_full().h(40.0).pl(38.0).pr(35.0).py(8.0).color(t.text).fill(t.surface).radius(8.0).border(if light && s.preferences.light == appearance::Light::Original { 0.0 } else { 1.0 }, t.rule).focus_ring(2.0, 1.0, t.ink)
        .on_edit(|s: &mut State| &mut s.schedules.query).on_input_key(|s: &mut State, event: &rune::KeyEvent, tx: &mut Tx| { if event.key == rune::Key::Escape { s.schedules.query.clear(); tx.blur(); true } else { false } }))
        .child(shell::icon(s, "Search", 15.0, t.subtle).absolute(13.0, 13.0))
        .child(if w.query.text.is_empty() { el().key("schedule-search-shortcut").role("button").label("Focus schedule search · /").focusable(true).absolute(365.0, 10.0).size(19.0, 20.6).radius(4.0).border(1.0, t.rule).center().focus_ring(2.0, 2.0, t.ink).child(text("/").font(font(12.0)).color(t.subtle)).on_press(|_: &mut State, tx: &mut Tx| tx.focus("schedule-search", true)) }
            else { shell::sidebar_tool(s, "schedule-search-clear", "Clear schedule search", "X", false, |s, tx| { s.schedules.query.clear(); tx.focus("schedule-search", true); }).size(24.0, 24.0).absolute(365.0, 8.0) });
    let mut filters = row().key("schedule-filters").role("group").label("Filter schedules").w_full().gap(8.0);
    for (key, label) in [("all", "All"), ("cron", "Recurring"), ("at", "One-time")] { filters = filters.child(filter(s, key, label)); }
    let mut sidebar = col().key("schedules-sidebar").role("navigation").label("Schedule projects").w(430.0).h_full().px(17.0).pt(23.0).fill(t.surface).radius(14.0).border(1.0, t.rule)
        .child(text("Schedules").font(TextStyle::new(20.0, 600.0).lh(25.0).tracking(-1.3)).color(t.text)).child(el().h(24.0))
        .child(row().w_full().h(30.0).gap(6.0).center_y().child(shell::summary_pill(s, planned, "planned", "working")).child(shell::summary_pill(s, errors, "errors", "input")).child(el().grow(1.0))
            .child(row().gap(4.0).child(shell::sidebar_tool(s, "schedules-sidebar-refresh", "Refresh schedules", "RefreshCw", true, |s, _| schedules::refresh(s)).disabled(w.busy || !s.controls.supports("schedules-v1")))
                .child(shell::sidebar_tool(s, "schedule-new", "New schedule", "Plus", true, crate::schedule_editor::create).disabled(disabled || s.projects.is_empty()))))
        .child(el().h(16.0)).child(search).child(el().h(8.0)).child(filters.h(40.0)).child(el().h(18.0));
    if let Some(message) = &w.error {
        sidebar = sidebar.child(col().key("schedule-sidebar-error").role("alert").w_full().padding(12.0).mb(16.0).gap(8.0).radius(8.0).border(1.0, t.rule)
            .child(text(message).font(TextStyle::new(11.0, 400.0).lh(20.9)).color(t.warning).w_full().wrap())
            .child(if w.data.is_some() { text("Showing the last successful snapshot. Changes are disabled.").font(font(11.0)).color(t.muted).w_full().wrap() } else { el() }));
    }
    sidebar.child(row().key("schedule-caption").w_full().px(2.0).h(17.05).center_y().child(text(format!("PROJECTS  {group_count:02}")).font(font(11.0).tracking(1.4)).color(t.subtle).grow(1.0))
        .child(text("SCHEDULES").font(font(11.0)).color(t.subtle))).child(el().h(10.0))
        .child(groups.grow(1.0).min_h(0.0).scroll(ScrollSpec::default()))
}

fn stored_when(task: &Schedule) -> String {
    if task.status == "failed" { return format!("Failed {} schedule", if task.kind == "at" { "one-time" } else { "recurring" }); }
    let Ok(date) = chrono::DateTime::parse_from_rfc3339(&task.next_run_at) else { return "Time unavailable".into(); };
    match task.timezone.parse::<chrono_tz::Tz>() {
        Ok(zone) => format!("{} {}", crate::regional::schedule(date.with_timezone(&zone).naive_local(), true), task.timezone),
        Err(_) => format!("{} (invalid stored timezone)", date.to_rfc3339()),
    }
}
fn config(s: &State, label: &str, value: El) -> El {
    row().w_full().flex_wrap().gap(17.0).center_y()
        .child(text(label).font(font(10.0)).color(s.preferences.theme().subtle).w(170.0))
        .child(value.grow(1.0).min_w(150.0))
}
pub(crate) fn action(s: &State, key: &str, label: &str, icon: Option<&str>, style: &str, callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme(); let danger = style == "danger";
    let mut body = row().key(key).role("button").label(label).focusable(true).h(36.0).px(12.0).gap(8.0).center().radius(8.0)
        .fill(if danger { appearance::mix(t.danger, t.surface, 0.12) } else if style == "primary" { t.row } else { t.surface })
        .border(if style == "primary" { 0.0 } else { 1.0 }, if danger { t.danger.alpha(0.45) } else { t.rule })
        .hover_fill(if danger { appearance::mix(t.danger, t.surface, 0.22) } else { t.hover }).focus_ring(2.0, 2.0, t.ink);
    if let Some(name) = icon { body = body.child(shell::icon(s, name, 16.0, if danger { t.danger } else { t.text })); }
    body.child(text(label).font(font(11.0)).color(if danger { t.danger } else { t.text })).on_press(callback)
}
fn selected(s: &State, task: &Schedule) -> El {
    let t = s.preferences.theme(); let w = &s.schedules;
    let project = s.projects.iter().find(|p| p.id == task.project_id).map_or(task.project_id.as_str(), |p| p.name.as_str());
    let disabled = !schedules::writable(s) || w.ops.locked();
    let status = match task.status.as_str() { "running" => "Dispatching", "failed" => "Failed", _ => "Planned" };
    let mut next = col().grow(1.0).min_w(0.0).gap(9.0)
        .child(text(match task.status.as_str() { "running" => "OCCURRENCE BEING DISPATCHED", "failed" => "NO FUTURE RUN PLANNED", _ => "NEXT PLANNED RUN" }).font(font(9.0).tracking(1.3)).color(t.subtle).w_full().wrap())
        .child(text(stored_when(task)).key("schedule-next-run").font(font(17.0).tracking(-0.5)).color(t.text).w_full().wrap())
        .child(text(format!("{} · {}", if task.kind == "at" { "One-time".into() } else { format!("Recurring · {}", task.expression) }, task.timezone)).font(font(10.0)).color(t.muted).w_full().wrap());
    if task.status == "planned" && let Ok(date) = chrono::DateTime::parse_from_rfc3339(&task.next_run_at) {
        next = next.child(text(format!("Your local time: {}", crate::regional::date_time(date.with_timezone(&chrono::Local).naive_local()))).key("schedule-local-time").font(font(10.0)).color(t.muted).w_full().wrap());
    }
    let mut page = col().w_full()
        .child(row().key("schedule-kicker").w_full().gap(9.0).center_y().child(shell::icon(s, "Clock3", 14.0, t.ink))
            .child(text("SCHEDULE").font(font(9.0).tracking(1.5)).color(t.ink)).child(text(format!("#{}", task.id)).font(font(9.0)).color(t.subtle)).child(el().grow(1.0))
            .child(text(status).key("schedule-status").role("status").font(font(10.0)).color(match task.status.as_str() { "failed" => t.danger, "running" => t.warning, _ => t.working })))
        .child(el().h(16.0)).child(text(task.title()).key("schedule-title").selectable(true).font(TextStyle::new(26.0, 500.0).lh(40.3).tracking(-1.0)).color(t.text).w_full().wrap())
        .child(el().h(30.0)).child(row().key("schedule-next-card").help(schedules::next_run(task)).w_full().px(25.0).py(24.0).gap(20.0).center_y().radius(10.0).fill(t.surface).border(1.0, t.rule)
            .child(next).child(shell::icon(s, "Clock3", 30.0, t.accent)))
        .child(el().h(34.0)).child(row().w_full().gap(15.0).center_y().child(heading(s, "Instruction").grow(1.0)).child(text("Full saved prompt").font(font(9.0)).color(t.subtle)))
        .child(text(task.prompt.as_deref().unwrap_or("The stored payload could not be decoded. The preview is not safe to edit.")).key("schedule-instruction").selectable(true).font(TextStyle::new(12.0, 400.0).lh(24.0)).color(t.muted).w_full().pt(21.0).pb(29.0).wrap().border_sides([0.0, 0.0, 1.0, 0.0], t.rule));
    let destination = task.thread_id.as_ref().map(|id| format!("Continue thread {id}")).unwrap_or_else(|| if task.notify_only { "Channel notification only".into() } else { "New conversation each run".into() });
    let settings = col().key("schedule-configuration").w_full().pt(27.0).pb(10.0).child(heading(s, "Configuration")).child(el().h(23.0))
        .child(col().w_full().gap(17.0)
            .child(config(s, "Project / channel", row().gap(8.0).center_y().child(shell::icon(s, "Hash", 12.0, t.text)).child(copy(s, project, 11.0))))
            .child(config(s, "Destination", copy(s, destination, 11.0)))
            .child(config(s, "Schedule", row().flex_wrap().gap(8.0).center_y().child(text(&task.expression).selectable(true).font(font(10.0)).color(t.text).wrap())
                .child(el().px(5.0).py(2.0).radius(3.0).border(1.0, t.rule).child(text(&task.timezone).font(font(9.0)).color(t.subtle)))))
            .child(config(s, "Agent / model", copy(s, format!("{} / {}", task.agent.as_deref().filter(|x| !x.is_empty()).unwrap_or("Default"), task.model.as_deref().filter(|x| !x.is_empty()).unwrap_or("project default")), 11.0)))
            .child(config(s, "Overlap policy", copy(s, if task.allow_concurrency { "Allow concurrent sessions" } else if task.kind == "at" { "Wait while the previous session is busy" } else { "Skip if the previous session is busy" }, 11.0))))
        .child(el().h(23.0));
    page = page.child(settings);
    if let Some(command) = &task.pre_run {
        page = page.child(col().key("schedule-prerun").w_full().mt(14.0).mb(25.0).child(heading(s, "Pre-run shell command"))
            .child(text(command).key("schedule-prerun-command").selectable(true).font(font(11.0)).color(t.text).w_full().padding(15.0).my(12.0).radius(8.0).fill(t.surface).border(1.0, t.rule).wrap())
            .child(text("This existing command runs on the Kimaki machine before dispatch, including Run now. It cannot be edited here.").font(TextStyle::new(10.0, 400.0).lh(19.0)).color(t.warning).w_full().wrap()));
    }
    if let Some(message) = &task.last_error { page = page.child(error(s, "schedule-dispatch-error", "Dispatch error", message).mt(15.0).mb(25.0)); }
    page = page.child(col().key("schedule-actions").w_full().mt(20.0).pt(28.0).border_sides([1.0, 0.0, 0.0, 0.0], t.rule).child(heading(s, "Actions"))
        .child(row().w_full().flex_wrap().gap(10.0).mt(18.0)
            .child(action(s, "schedule-run", "Run now", Some("Play"), "primary", |s, tx| schedules::confirm(s, "run", tx)).disabled(disabled || !task.editable))
            .child(action(s, "schedule-edit", "Edit schedule", None, "outline", crate::schedule_editor::edit).disabled(disabled || !task.editable || task.prompt.is_none()))
            .child(action(s, "schedule-delete", "Delete schedule…", Some("Trash2"), "danger", |s, tx| schedules::confirm(s, "delete", tx)).disabled(disabled)))
        .child(text(format!("{} Dispatch is not AI completion. Deleting a routine does not stop an already dispatched session.", if task.kind == "at" { "Run now consumes this one-time occurrence. A pre-run skip can also remove it." } else { "Run now dispatches an occurrence and advances its next planned time." }))
            .key("schedule-safety-note").font(TextStyle::new(10.0, 400.0).lh(19.0)).color(t.subtle).w_full().max_w(630.0).mt(16.0).wrap()));
    let details = col().key("schedule-technical-details").w_full().mt(18.0)
        .child(el().key("schedule-details-toggle").role("button").label("Technical details").expanded(w.details).controls("schedule-details-body").focusable(true).min_h(30.0).focus_ring(2.0, 2.0, t.ink)
            .child(row().gap(7.0).center_y().child(shell::icon(s, if w.details { "ChevronDown" } else { "ChevronRight" }, 12.0, t.subtle)).child(text("Technical details").font(font(10.0)).color(t.subtle)))
            .on_press(|s: &mut State| s.schedules.details = !s.schedules.details))
        .child(if w.details { copy(s, format!("{}\nEditable: {}\nRevision: {}\nLast successful inventory: {} (backend Unix milliseconds)\nSchedule names: {}", schedules::next_run(task), task.editable, task.revision, w.data.as_ref().map_or(0, |d| d.checked_at), if w.data.as_ref().is_some_and(|d| d.names_supported) && s.controls.supports("schedule-names-v1") { "supported" } else { "unavailable" }), 10.0).key("schedule-details-body").color(t.subtle) } else { el() });
    page.child(details)
}
pub fn view(s: &State) -> El {
    let t = s.preferences.theme(); let w = &s.schedules;
    let task = w.data.as_ref().and_then(|d| d.schedules.iter().find(|task| Some(task.id) == w.selected));
    let project = task.and_then(|task| s.projects.iter().find(|p| p.id == task.project_id)).map_or("Schedules", |p| p.name.as_str());
    let mut page = col().key("schedule-page").w_full().max_w(800.0);
    if w.ops.record.is_some() || w.ops.error.is_some() || w.ops.link_error.is_some() { page = page.child(schedules::operation_notice(s).mb(24.0)); }
    if !s.controls.supports("schedules-v1") { page = page.child(error(s, "schedules-unsupported", "Schedules unavailable", "Schedules require a connected bridge with schedules-v1 support. No requests or changes are made on unsupported bridges.").mb(24.0)); }
    if let Some(message) = &w.error {
        let mut detail = message.clone();
        if let Some(cached) = &w.data {
            detail.push('\n');
            if let Some(time) = crate::regional::time_ms(cached.checked_at) {
                detail.push_str(&format!("Last successful refresh: {time}. "));
            }
            detail.push_str("Displayed data may be stale; changes are disabled.");
        }
        page = page.child(error(s, "schedules-error", "Schedules unavailable", &detail).mt(15.0).mb(25.0));
    }
    page = page.child(if let Some(task) = task { selected(s, task) } else {
        col().key("schedules-empty").w_full().max_w(400.0).my(70.0).gap(25.0).center()
            .child(shell::icon(s, "Clock3", 32.0, t.subtle))
            .child(text(if w.busy && w.data.is_none() { "Loading schedules…" } else if w.data.is_some() { "No schedules yet" } else { "Project schedules" }).font(TextStyle::new(20.0, 500.0)).color(t.text).wrap())
            .child(text(if w.data.is_some() { "Use New schedule in the sidebar to create a routine for any registered project." } else { "Connect the updated local Kimaki bridge to load and manage routines." }).font(font(11.0)).color(t.subtle).w_full().wrap())
            .child(action(s, "schedule-open-sidebar", "Open schedules sidebar", None, "outline", |s, tx| { s.preferences.sidebar_hidden = false; s.save_preferences(); tx.focus("schedule-search", true); }))
    });
    col().key("schedules-workspace").grow(1.0).min_w(0.0).h_full().padding(1.0).fill(t.surface).radius(14.0).clip_rounded(14.0).border(1.0, t.rule)
        .child(row().key("schedule-header").w_full().h(90.0).px(24.0).py(18.0).gap(12.0).center_y().border_sides([0.0, 0.0, 1.0, 0.0], t.rule)
            .child(col().grow(1.0).min_w(0.0).gap(6.0)
                .child(row().w_full().gap(7.0).center_y().child(el().size(24.0, 24.0).radius(7.0).fill(appearance::mix(t.accent, t.surface, 0.09)).center().child(text("#").font(font(14.0)).color(t.ink)).a11y_hidden())
                    .child(text(project).font(font(11.0)).color(t.subtle).grow(1.0).min_w(0.0).truncate()))
                .child(text(task.map_or("Project schedules".into(), Schedule::title)).key("schedule-header-title").font(TextStyle::new(14.0, 500.0).lh(21.7)).color(t.text).w_full().truncate()))
            .child(shell::sidebar_tool(s, "schedules-refresh", "Refresh schedules", "RefreshCw", false, |s, _| schedules::refresh(s)).size(36.0, 36.0).disabled(w.busy || !s.controls.supports("schedules-v1")))
            .child(shell::sidebar_tool(s, "schedules-close", "Return to conversation", "X", false, |s, tx| { s.schedules.visible = false; crate::reading::restore(s, tx); }).size(36.0, 36.0)))
        .child(col().key("schedules-document").w_full().grow(1.0).min_h(0.0).px(48.0).py(32.0).items_center().scroll(ScrollSpec::default()).child(page))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(light: bool) -> State {
        let mut s = crate::initial(); s.demo = true; s.schedules.visible = true;
        s.preferences = appearance::Preferences { mode: if light { appearance::Mode::Light } else { appearance::Mode::Dark }, dark: appearance::Dark::Charcoal, ..Default::default() };
        s.projects = vec![crate::client::Project { id: "100000000000000010".into(), name: "Fixture".into(), sessions: vec![] }];
        s.schedules.data = Some(serde_json::from_value(serde_json::json!({"schedules":[{
            "id":1,"projectId":"100000000000000010","name":"Weekly café review","status":"planned","kind":"cron",
            "expression":"0 12 * * 1","timezone":"America/Bogota","nextRunAt":"2027-01-04T17:00:00Z",
            "prompt":"Full instruction\nCafé","preview":"Short preview","threadId":null,"notifyOnly":false,
            "agent":null,"model":null,"preRun":"git status --short","allowConcurrency":false,"lastError":null,
            "revision":"a".repeat(64),"editable":true}],"checkedAt":123,"namesSupported":true})).unwrap());
        s.schedules.selected = Some(1); s
    }
    #[test]
    fn sidebar_matches_source_geometry_and_light_selection() {
        for light in [false, true] {
            let mut rt = rune::Runtime::new(state(light), |s, _| sidebar(s), (430.0, 878.0), rune::Env::new(!light, 1.0)); rt.frame(0.0);
            assert_eq!(rt.presented("schedule-search").unwrap().0, [17.0, 118.0, 396.0, 40.0]);
            assert_eq!(rt.presented("schedules-sidebar-refresh").unwrap().0, [349.0, 72.0, 30.0, 30.0]);
            assert_eq!(rt.presented("schedule-1").unwrap().0[3], 61.0);
            for filter in ["all", "cron", "at"] { assert_eq!(rt.presented(&format!("schedule-filter-{filter}")).unwrap().0[1], 166.0); }
            let elements = rt.elements();
            let surface = elements.iter().find(|e| e.key.as_deref() == Some("schedule-row-surface-1")).unwrap();
            assert_eq!(surface.fill, if light { rt.state.preferences.light_cards().selection } else { rt.state.preferences.theme().row });
            assert!(rt.state.composer.outgoing.is_empty()); assert!(!rt.state.schedules.ops.busy);
        }
    }
    #[test]
    fn document_preserves_saved_text_and_never_duplicates_hidden_sidebar() {
        let mut rt = rune::Runtime::new(state(false), |s, _| view(s), (896.0, 878.0), rune::Env::new(true, 1.0)); rt.frame(0.0);
        assert_eq!(rt.presented("schedule-header").unwrap().0[3], 90.0);
        let elements = rt.elements();
        assert_eq!(elements.iter().find(|e| e.key.as_deref() == Some("schedule-instruction")).unwrap().text.as_deref(), Some("Full instruction\nCafé"));
        assert!(elements.iter().any(|e| e.key.as_deref() == Some("schedule-prerun-command")));
        assert!(!elements.iter().any(|e| e.key.as_deref() == Some("schedules-sidebar")));
        assert!(rt.state.composer.outgoing.is_empty()); assert!(rt.state.schedules.confirmation.is_none());
    }
    #[test]
    fn dates_use_stored_zone_and_explicit_failure_fallbacks() {
        let mut task = state(false).schedules.data.unwrap().schedules.remove(0);
        let noon = chrono::NaiveDate::from_ymd_opt(2027, 1, 4).unwrap().and_hms_opt(12, 0, 0).unwrap();
        assert_eq!(stored_when(&task), format!("{} America/Bogota", crate::regional::schedule(noon, true)));
        task.timezone = "Invalid/Zone".into(); assert!(stored_when(&task).contains("invalid stored timezone"));
        task.next_run_at = "invalid".into(); assert_eq!(stored_when(&task), "Time unavailable");
        task.status = "failed".into(); assert_eq!(local_when(&task), "Failed · not scheduled");
        assert_eq!(stored_when(&task), "Failed recurring schedule");
        task.status = "running".into(); assert_eq!(local_when(&task), "Dispatching");
    }
}
