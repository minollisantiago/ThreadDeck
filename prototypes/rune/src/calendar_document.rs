//! Calendar workspace chrome and evidence dialogs.
use super::*;
use presentation::{font, label, muted};
use rune::{el, text};

pub(super) fn button(s: &State, key: &str, title: &str, icon: Option<&str>, outline: bool, callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme(); let mut out = row().key(key).role("button").label(title).help(title).focusable(true).h(36.0).px(12.0).gap(8.0).center().radius(8.0)
        .fill(t.surface).border(if outline { 1.0 } else { 0.0 }, t.rule).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink);
    if let Some(name) = icon { out = out.child(crate::shell::icon(s, name, 15.0, t.text)); }
    out.child(text(title).font(font(11.0)).color(t.text)).on_press(callback)
}
fn tool(s: &State, key: &str, title: &str, icon: &str, callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    crate::shell::sidebar_tool(s, key, title, icon, false, callback).size(30.0, 32.0)
}
fn display_clock(value:i64,zone:&str,format:&str)->String {
    chrono::DateTime::from_timestamp_millis(value).and_then(|d|zone.parse::<chrono_tz::Tz>().ok().map(|tz|d.with_timezone(&tz).format(format).to_string())).unwrap_or_else(||"Time unavailable".into())
}
fn settings_open(s: &mut State, tx: &mut Tx) { s.plugins.calendar_view.settings = true; tx.focus("calendar-from", true); }
fn project_menu(s: &mut State, tx: &mut Tx) {
    let Some(report) = &s.plugins.calendar_view.report else { return; };
    let id = report.id.clone(); let directories: Vec<_> = report.data.projects.iter().map(|p| p.directory.clone()).collect();
    let mut menu = rune::PopupMenu::new().item(rune::PopupItem::new("all", "All report projects"));
    for (i, p) in report.data.projects.iter().enumerate() { menu = menu.item(rune::PopupItem::new(format!("project-{i}"), &p.name)); }
    tx.popup_menu(menu, "calendar-summary-all", move |s: &mut State, picked, _| {
        if s.plugins.calendar_view.report.as_ref().is_none_or(|report| report.id != id) { return; }
        if picked == Some("all") { s.plugins.calendar_view.filter = None; }
        else if let Some(directory) = picked.and_then(|key| key.strip_prefix("project-")).and_then(|index| index.parse::<usize>().ok()).and_then(|i| directories.get(i)) { s.plugins.calendar_view.filter = Some(directory.clone()); }
    });
}
fn collecting(s: &State) -> bool {
    let w = &s.plugins.calendar_view;
    w.refreshing || (!w.busy && w.read_mode != ReadMode::Status) || s.plugins.calendar_collection.dispatching
}
fn refresh_badge(s: &State, compact: bool) -> El {
    use crate::appearance::{hex, mix};
    let t = s.preferences.theme();
    let w = &s.plugins.calendar_view;
    let busy = collecting(s) || w.busy;
    let blocked = w.saved.is_none() && crate::calendar_collection::blocked(s);
    let failed = !busy && (w.error.is_some() || blocked);
    let ready = !busy && !failed && w.saved.is_none() && w.report.is_some();
    let (label, short, color) = if busy {
        ("Updating calendar…", "Updating…", t.warning)
    } else if blocked {
        ("Refresh blocked", "Blocked", t.danger)
    } else if failed {
        ("Update failed", "Failed", t.danger)
    } else if w.saved.is_some() {
        ("Saved snapshot", "Saved", t.muted)
    } else if ready {
        ("Calendar updated", "Updated", t.working)
    } else { ("No report yet", "No report", t.muted) };
    let status = if collecting(s) {
        "Collecting activity… You can keep using conversations.".into()
    } else if w.busy {
        "Loading calendar…".into()
    } else if let Some(error) = &w.error {
        error.clone()
    } else if blocked {
        "Refresh unavailable. Check collection status.".into()
    } else if let Some(r) = &w.report {
        format!("{} · Updated {}{}", r.data.timezone, clock(r.generated_at, &r.data.timezone), if w.saved.is_some() { " · Saved snapshot" } else { "" })
    } else { "No cached report yet.".into() };
    let mut hush = crate::voice_ui::working_hush(s, busy);
    if ready || failed {
        // The sprite's monitor is 21×13. Draw the mark in whole pixels.
        let mut screen = el().pin(Some(24.0), Some(5.0), None, None).size(21.0, 13.0).fill(hex("#1a112a"));
        let points = if ready { [(4,6),(6,8),(8,8),(10,6),(12,4),(14,2)] }
                     else { [(6,2),(12,2),(8,4),(10,6),(6,8),(12,8)] };
        for (x,y) in points {
            screen = screen.child(el().pin(Some(x as f32), Some(y as f32), None, None).size(3.0,3.0).fill(color));
        }
        hush = hush.child(screen);
    }
    let can_refresh = !busy && crate::calendar_collection::writable(s);
    let retry = failed && can_refresh;
    let action = if retry { "Retry" } else { "Refresh calendar" };
    let size = if compact { 11.0 } else { 12.0 };
    let bg = mix(color, t.surface, 0.09);
    row().key("calendar-status").role("status").label(format!("{label} · {status}"))
        .size(if compact { 168.0 } else { 240.0 }, 34.0).center_y().radius(7.0)
        .fill(bg).border(1.0, mix(color, t.surface, 0.42))
        .child(row().key("calendar-read").role("button").label(format!("Read report status · {status}"))
            .help(format!("Read cached status, never collect\n{status}")).focusable(true).focus_ring(2.0, 1.0, t.ink)
            .h(32.0).grow(1.0).pl(8.0).gap(if compact { 5.0 } else { 9.0 }).center_y()
            .child(hush).child(text(if compact { short } else { label }).font(font(size)).color(color))
            .on_press(|s: &mut State| read(s, ReadMode::Status)).disabled(busy || !allowed(s)))
        .child(el().size(1.0, 17.0).fill(mix(color, bg, 0.36)))
        .child(row().key("calendar-collect").role("button").label(action).help(action).focusable(true)
            .focus_ring(2.0, 1.0, t.ink).hover_fill(t.row).radius(6.0).h(32.0).px(if compact { 8.0 } else { 12.0 }).center()
            .child(if retry { text("Retry").font(font(size)).color(color) } else { crate::shell::icon(s, "RefreshCw", 14.0, color) })
            .on_press(|s: &mut State| read(s, ReadMode::Force)).disabled(!can_refresh))
}
fn toolbar(s: &State) -> El {
    let t = s.preferences.theme(); let w = &s.plugins.calendar_view;
    let range = w.report.as_ref().map(|r| &r.request).or(w.request.as_ref());
    let format_date = |value: &str| date(value).map(|d| d.format("%b %-d").to_string()).unwrap_or_else(|_| value.into());
    let range_text = range.map_or("Choose dates".into(), |r| format!("{} – {}", format_date(&r.from), format_date(&r.to)));
    let title = text("Calendar").font(TextStyle::new(13.0, 600.0).lh(18.2)).color(t.text).mr(8.0);
    let nav = row().key("calendar-week-nav").gap(3.0).center_y()
        .child(tool(s, "calendar-previous", "Previous week", "ChevronLeft", |s, _| shift(s, -7)).disabled(w.busy))
        .child(button(s, "calendar-range-settings", &range_text, None, false, settings_open).w(145.0).h(32.0).px(4.0)
            .child(text(range.map_or("", |r| &r.from[..4])).font(font(10.0)).color(t.muted)))
        .child(tool(s, "calendar-next", "Next week", "ChevronRight", |s, _| shift(s, 7)).disabled(w.busy))
        .child(button(s, "calendar-this-week", "This week", None, true, |s, _| {
            let zone = s.plugins.calendar_view.report.as_ref().map(|r| r.request.timezone.clone()).or_else(|| s.plugins.calendar_view.request.as_ref().map(|r| r.timezone.clone())).unwrap_or_else(|| "UTC".into());
            match Request::week(&zone) { Ok(r) => browse(s, r), Err(e) => s.plugins.calendar_view.error = Some(e) }
        }).h(28.0).px(8.0).radius(6.0).ml(5.0).disabled(w.busy));
    let filter = w.filter.as_ref().and_then(|dir| w.report.as_ref().and_then(|r| r.data.projects.iter().find(|p| &p.directory == dir))).map_or("All report projects", |p| p.name.as_str());
    let compact = w.timeline_width <= 820.0;
    let actions = row().gap(8.0).center_y()
        .child(refresh_badge(s, compact))
        .child(tool(s, "calendar-settings", "Dates and reporting timezone", "SlidersHorizontal", settings_open));
    let width = (w.timeline_width - if compact { 660.0 } else { 724.0 }).clamp(90.0, 196.0);
    let filter = row().key("calendar-summary-all").role("button").label(format!("Filter calendar project: {filter}")).help("Display filter only; does not change the collected report").focusable(true).w(width).h(34.0).px(12.0).gap(6.0).center_y().radius(7.0).border(1.0, t.rule).focus_ring(2.0, 2.0, t.ink)
        .child(text(filter).font(font(12.0)).color(t.text).grow(1.0).min_w(0.0).truncate()).child(crate::shell::icon(s, "ChevronDown", 14.0, t.text)).on_press(project_menu);
    if w.timeline_width < 750.0 {
        let mut top = row().w_full().gap(8.0).center_y();
        if w.timeline_width > 450.0 { top = top.child(title); }
        col().key("calendar-toolbar").w_full().px(10.0).py(8.0).gap(6.0).border_sides([0.0, 0.0, 1.0, 0.0], t.rule)
            .child(top.child(filter.grow(1.0).min_w(0.0)).child(actions)).child(nav)
    } else {
        row().key("calendar-toolbar").w_full().h(52.0).px(14.0).py(8.0).gap(12.0).center_y().border_sides([0.0, 0.0, 1.0, 0.0], t.rule)
            .child(title).child(nav).child(el().grow(1.0).min_w(0.0)).child(filter).child(actions)
    }
}
fn settings(s: &State) -> El {
    let t = s.preferences.theme(); let w = &s.plugins.calendar_view;
    if let Some(picker) = w.picking { return dates::view(s, picker); }
    let mut form = col().key("calendar-settings-form").w_full().max_w(420.0).max_h(780.0).padding(17.0).gap(12.0).fill(t.surface).radius(12.0).border(1.0, t.rule).scroll(ScrollSpec::default())
        .child(row().w_full().gap(12.0).center_y().child(label(s, "Dates and reporting timezone", 12.0).font(TextStyle::new(12.0, 600.0)).grow(1.0))
            .child(tool(s, "calendar-settings-close", "Close calendar settings", "X", |s, _| s.plugins.calendar_view.settings = false)))
        .child(row().w_full().gap(12.0)
            .child(field(s, &w.from, "calendar-from", "From", |s| &mut s.plugins.calendar_view.from).w(0.0).grow(1.0))
            .child(field(s, &w.to, "calendar-to", "To", |s| &mut s.plugins.calendar_view.to).w(0.0).grow(1.0)))
        .child(field(s, &w.zone, "calendar-zone", "Reporting timezone", |s| &mut s.plugins.calendar_view.zone))
        .child(muted(s, "1–7 inclusive calendar days. Default week: Sunday–Saturday. Missing or stale reports refresh automatically.").key("calendar-range-help"));
    if let Some((_, e)) = &w.validation { form = form.child(muted(s, e).key("calendar-settings-error").role("alert").color(t.danger)); }
    form = form.child(row().w_full().justify_end().child(button(s, "calendar-apply", "Show range", None, true, |s, _| apply(s)).disabled(w.busy)))
        .child(muted(s, w.report.as_ref().map_or("No cached report yet.".into(), |r| format!("{} – {} · {}\nCollected {}{}", r.request.from, r.request.to, r.data.timezone, clock(r.generated_at, &r.data.timezone), if w.saved.is_some() { " · Saved snapshot; use This week to return to browsing. Refresh unavailable." } else { "" }))).key("calendar-report").pt(12.0).border_sides([1.0, 0.0, 0.0, 0.0], t.rule))
        .child(row().key("calendar-settings-advanced").role("button").label("Saved snapshots and report evidence").expanded(w.settings_advanced).focusable(true).w_full().min_h(28.0).gap(5.0).center_y().focus_ring(2.0,2.0,t.ink)
            .child(crate::shell::icon(s,if w.settings_advanced {"ChevronDown"} else {"ChevronRight"},10.0,t.muted))
            .child(text("Saved snapshots and report evidence").font(font(11.0)).color(t.muted)).on_press(|s:&mut State|s.plugins.calendar_view.settings_advanced=!s.plugins.calendar_view.settings_advanced));
    if w.settings_advanced {
        form = form.child(field(s, &w.projects, "calendar-projects", "Reporting project directories (one per line, empty: all)", |s| &mut s.plugins.calendar_view.projects))
        .child(field(s, &w.saved_input, "calendar-saved-id", "Saved snapshot UUID or calendar-report link", |s| &mut s.plugins.calendar_view.saved_input))
        .child(button(s, "calendar-saved-open", "Open saved snapshot", None, true, |s, _| saved(s)).disabled(w.busy))
        .child(button(s, "calendar-evidence-toggle", if w.evidence { "Hide full report evidence" } else { "Inspect full report evidence" }, None, false, |s, _| s.plugins.calendar_view.evidence = !s.plugins.calendar_view.evidence));
    if w.evidence { form = form.child(muted(s, w.raw.as_ref().map_or("No retained report".into(), |v| serde_json::to_string_pretty(v).unwrap_or_default())).key("calendar-evidence")); }
        form = form.child(button(s, "calendar-close", "Back to Plugins", None, false, |s, tx| { s.plugins.calendar_view.settings = false; s.plugins.calendar_view.visible = false; tx.focus("plugin-calendar-open", true); }));
    }
    col().key("calendar-settings-dialog").role("dialog").label("Dates and reporting timezone").absolute(0.0, 0.0).w_full().h_full().pt(64.0).pr(24.0).pb(20.0).items_end().focus_return("calendar-settings").modal_tx(true, |s: &mut State, _| s.plugins.calendar_view.settings = false).child(form)
}
fn diff(s: &State, stats: Option<&Diff>) -> El {
    let t = s.preferences.theme(); let light = s.preferences.mode == crate::appearance::Mode::Light;
    if let Some(stats) = stats {
        row().w_full().gap(10.0).flex_wrap()
            .child(text(format!("+{}", stats.added)).font(TextStyle::new(12.0, 650.0)).color(crate::appearance::hex(if light { "#16743a" } else { "#57d48a" })))
            .child(text(format!("-{}", stats.deleted)).font(TextStyle::new(12.0, 650.0)).color(crate::appearance::hex(if light { "#c52b3b" } else { "#ff8085" })))
            .child(text(if stats.binary > 0.0 { format!("{} binary files", stats.binary) } else { String::new() }).font(font(11.0)).color(t.muted))
    } else { muted(s, "Diff statistics unavailable (not zero)") }
}
pub(super) struct Preview { index: usize, visible: bool, opening: bool, due: f64 }

pub(super) fn preview_event(s: &mut State, index: usize, inside: bool, keyboard: bool, tx: &mut Tx) {
    let w = &mut s.plugins.calendar_view;
    if inside {
        let delay = if keyboard { 0.0 } else { 0.25 };
        w.preview = Some(Preview { index, visible: keyboard, opening: true, due: tx.t()+delay });
        tx.wake_after(std::time::Duration::from_secs_f64(delay));
    } else if let Some(p) = &mut w.preview && p.index == index {
        // Allow the pointer to cross the ten-pixel gap into a scrollable card.
        p.opening = false; p.due = tx.t()+0.16;
        tx.wake_after(std::time::Duration::from_millis(160));
    }
}
pub(super) fn poll_preview(s:&mut State, now:f64, tx:&mut Tx) -> bool {
    let blocked = !s.plugins.visible || !allowed(s) || s.shell.popup.is_some();
    let w=&mut s.plugins.calendar_view;
    let Some(p)=&mut w.preview else { return false; };
    if blocked || !w.visible || w.settings || w.selected.is_some() || w.repository_selected.is_some() || w.report.is_none() {
        w.preview=None; return true;
    }
    if p.visible==p.opening {return false;}
    if now<p.due {tx.wake_after(std::time::Duration::from_secs_f64(p.due-now));return false;}
    if p.opening {p.visible=true;} else {w.preview=None;}
    true
}
fn event_card(s:&State, r:&Report, index:usize) -> Option<El> {
    let b=r.data.blocks.get(index)?;
    let session=r.data.sessions.iter().find(|item|item.id==b.session)?;
    let t=s.preferences.theme();let zone=&r.data.timezone;
    let duration=if b.start==b.end {"Duration unknown".into()} else {format!("{} estimated activity",presentation::hours(b.duration/60.0))};
    let mut card=col().key("calendar-event-preview").role("tooltip").label(&session.title)
        .anchored_fit(format!("calendar-block-{index}"),rune::Side::Right,rune::Align::Start,10.0).anchored_margin(12.0)
        .w(380.0_f32.min(s.responsive.width-24.0)).max_h(520.0_f32.min(s.responsive.height-74.0))
        .fill(t.surface).border(1.0,t.rule).radius(12.0).shadow(12.0,36.0,rune::Color::BLACK.alpha(0.2))
        .padding(16.0).gap(8.0).scroll(ScrollSpec::default())
        .on_hover_change(move |s:&mut State,inside,tx| {
            if inside {if let Some(p)=&mut s.plugins.calendar_view.preview {p.opening=true;}}
            else {preview_event(s,index,false,false,tx);}
        })
        .child(row().w_full().gap(7.0).center_y().child(el().size(7.0,7.0).radius(2.0).fill(presentation::project_color(s,&session._color)))
            .child(text(&session.project).font(font(11.0)).color(t.muted).grow(1.0).min_w(0.0).truncate()))
        .child(text(&session.title).font(TextStyle::new(14.0,600.0).lh(21.0)).color(t.text).w_full().wrap_anywhere())
        .child(muted(s,format!("{} – {}\n{zone} · {duration}",display_clock(b.start,zone,"%b %-d · %-I:%M %p"),display_clock(b.end,zone,"%-I:%M %p"))).font(font(10.0)))
        .child(col().w_full().gap(2.0).py(9.0).border_sides([1.0,0.0,1.0,0.0],t.rule)
            .child(label(s,if session.models.is_empty(){"Model unavailable".into()}else{session.models.join(", ")},11.0))
            .child(label(s,presentation::tokens(b.usage.as_ref()).replace("tokens","event tokens"),11.0)))
        .child(changes(s,session))
        .child(muted(s,if session.possible.is_empty(){session.status.clone()}else{format!("{} · {} possible repository/time matches (not confirmed)",session.status,session.possible.len())}));
    for (heading,body) in [("First recorded request",&session.prompt),("Recorded outcome",&session.outcome)] {
        if !body.is_empty(){card=card.child(col().w_full().gap(3.0).child(muted(s,heading).font(font(9.0)))
            .child(text(body).font(font(11.0)).color(t.text).w_full().wrap_anywhere().max_lines(3)));}
    }
    if !session.commits.is_empty() {
        card=card.child(muted(s,"Confirmed commits").font(font(9.0)));
        for c in session.commits.iter().take(3) {
            card=card.child(row().gap(8.0).w_full().child(text(c.hash.chars().take(7).collect::<String>()).font(font(10.0)).color(t.muted))
                .child(text(&c.subject).font(font(11.0)).color(t.text).grow(1.0).min_w(0.0).truncate()));
        }
        if session.commits.len()>3 {card=card.child(muted(s,format!("+{} more in details",session.commits.len()-3)));}
    }
    Some(card.child(muted(s,"Click the event or press Enter for full details").font(font(10.0)).pt(10.0).border_sides([1.0,0.0,0.0,0.0],t.rule)))
}
fn changes(s:&State,session:&Session)->El {
    let t=s.preferences.theme();
    if session.status.starts_with("Git") {muted(s,"Commit and file evidence unavailable")} else if session.commits.is_empty() {label(s,"No linked commits · this does not imply unfinished work.",12.0)} else {
        let files=session.commits.iter().flat_map(|c|&c.files).collect::<HashSet<_>>().len();
        let stats:Vec<_>=session.commits.iter().filter_map(|c|c.stats.as_ref()).collect();
        let total=if stats.is_empty() {None} else {Some(Diff {added:stats.iter().map(|v|v.added).sum(),deleted:stats.iter().map(|v|v.deleted).sum(),binary:stats.iter().map(|v|v.binary).sum()})};
        let mut changes=row().w_full().flex_wrap().gap(10.0).center_y()
            .child(text(format!("{} {} · {files} {} changed",session.commits.len(),if session.commits.len()==1 {"commit"} else {"commits"},if files==1 {"file"} else {"files"})).font(font(12.0)).color(t.text))
            .child(diff(s,total.as_ref()).w(120.0));
        if stats.len()<session.commits.len() {changes=changes.child(text("Partial line statistics").font(font(11.0)).color(t.muted));}changes
    }
}
fn detail(s: &State, r: &Report, b: &Block, session: &Session) -> El {
    let t = s.preferences.theme(); let w = &s.plugins.calendar_view;
    let mut body = col().key("calendar-detail-evidence").w_full().px(22.0).pt(4.0).pb(22.0).gap(8.0)
        .child(muted(s, format!("{} – {}\n{} · {}", display_clock(b.start, &r.data.timezone,"%b %-d, %Y, %-I:%M %p"), display_clock(b.end, &r.data.timezone,"%b %-d, %Y, %-I:%M %p"), r.data.timezone, if b.duration == 0.0 { "Duration unknown".into() } else { presentation::hours(b.duration/60.0) })).mt(4.0));
    let mut facts = row().w_full().flex_wrap().gap(8.0);
    for value in [if session.models.is_empty() { "Model unavailable".into() } else { session.models.join(", ") }, session.status.clone(), format!("{} event tokens{}", b.usage.as_ref().filter(|u| u.recorded > 0.0).map_or("Unavailable".into(), |u| presentation::compact(u.total)), if b.usage.as_ref().is_some_and(|u| u.missing > 0.0) { " · partial" } else { "" })] {
        facts = facts.child(text(value).font(font(10.0)).color(t.muted).px(8.0).py(5.0).radius(5.0).border(1.0, t.rule));
    }
    body = body.child(facts);
    body=body.child(changes(s,session).mt(12.0));
    for (title, value) in [("First recorded request", &session.prompt), ("Recorded outcome", &session.outcome)] {
        body = body.child(label(s, title, 12.0).font(TextStyle::new(12.0, 600.0)).mt(16.0)).child(label(s, value, 12.0).font(TextStyle::new(12.0, 400.0).lh(20.4)).color(t.muted));
    }
    body = body.child(label(s, "Confirmed commits", 12.0).font(TextStyle::new(12.0, 600.0)).mt(16.0));
    if session.commits.is_empty() { body = body.child(muted(s, "No linked commits. This does not imply unfinished work.")); }
    for (i, c) in session.commits.iter().enumerate() {
        body = body.child(col().key(format!("calendar-detail-commit-{i}")).w_full().py(12.0).gap(5.0).border_sides([1.0, 0.0, 0.0, 0.0], t.rule)
            .child(label(s, &c.subject, 12.0).font(TextStyle::new(12.0, 600.0))).child(label(s, c.hash.chars().take(7).collect::<String>(), 12.0)).child(diff(s, c.stats.as_ref())).child(label(s, c.files.join("\n"), 12.0).color(t.muted).mt(3.0)));
    }
    if !session.possible.is_empty() { body = body.child(muted(s, format!("{} repository/time-only matches are possible, not confirmed.", session.possible.len()))); }
    body = body.child(row().key("calendar-detail-source-toggle").role("button").label("Source details").expanded(w.source_details).focusable(true).w_full().min_h(28.0).gap(5.0).center_y().focus_ring(2.0, 2.0, t.ink)
        .child(crate::shell::icon(s, if w.source_details { "ChevronDown" } else { "ChevronRight" }, 10.0, t.text)).child(text("Source details").font(font(12.0)).color(t.text))
        .on_press(|s: &mut State| s.plugins.calendar_view.source_details = !s.plugins.calendar_view.source_details));
    if w.source_details {
        body = body.child(muted(s, format!("{}\n{}\nCollected {}\nExact interval: {} – {}\nOutcomes describe retained evidence at the reporting cutoff, not a current completion audit.\n{} estimated total session activity\n{}\nBlock usage: {}", session.directory, session.id, clock(r.generated_at, &r.data.timezone),clock(b.start,&r.data.timezone),clock(b.end,&r.data.timezone), presentation::hours(session.estimated_hours), usage(session.usage.as_ref()), usage(b.usage.as_ref()))).key("calendar-detail-source"))
            .child(muted(s, "Possible repository/time-only matches (not confirmed):")).child(commits(s, &session.possible));
    }
    if let Some(e) = &w.error { body = body.child(muted(s, e).key("calendar-detail-error").role("alert").color(t.danger)); }
    let mut footer = row().w_full().px(22.0).py(16.0).gap(12.0).center_y().border_sides([1.0, 0.0, 0.0, 0.0], t.rule)
        .child(button(s, "calendar-open-session", "Open thread", Some("MessageSquare"), false, |s, _| open_session(s))
            .disabled(w.linking || session.thread.is_none() || !s.chat_header.connected()).opacity(if w.linking || session.thread.is_none() || !s.chat_header.connected() { 0.5 } else { 1.0 }))
        .child(el().grow(1.0));
    if let Some(thread) = session.thread.as_ref().filter(|id| crate::identity::valid_id(id)) && crate::identity::valid_id(&session.guild) {
        let url = format!("https://discord.com/channels/{}/{thread}", session.guild);
        footer = footer.child(button(s, "calendar-original-discord", "Original Discord thread", Some("ArrowUpRight"), false, move |s, tx| {
            if let Err(e) = tx.open_url_then(&url, |s: &mut State, result, _| { if let Err(e) = result { s.plugins.calendar_view.error = Some(format!("Could not open original Discord thread: {e}")); } }) { s.plugins.calendar_view.error = Some(format!("Could not open original Discord thread: {e}")); }
        }));
    }
    footer = footer.child(button(s, "calendar-detail-dismiss", "Close", None, true, |s, _| s.plugins.calendar_view.selected = None));
    el().key("calendar-detail").role("dialog").label("Recorded activity details").absolute(0.0, 0.0).w_full().h_full().padding(20.0).center().fill(crate::appearance::hex("#000000").alpha(0.53)).focus_return(w.detail_return.clone()).modal_tx(true, |s: &mut State, _| s.plugins.calendar_view.selected = None)
        .child(col().w_full().max_w(680.0).max_h(820.0).radius(14.0).clip_rounded(14.0).fill(t.surface).border(1.0, t.rule)
            .child(row().w_full().padding(23.0).gap(16.0)
                .child(col().grow(1.0).min_w(0.0).gap(8.0).child(text(&session.project).font(font(9.0).tracking(0.54)).color(t.muted))
                    .child(label(s, &session.title, 19.0).font(TextStyle::new(19.0, 600.0).lh(26.6))))
                .child(tool(s, "calendar-detail-close", "Close activity details", "X", |s, _| s.plugins.calendar_view.selected = None)))
            .child(body.max_h(560.0).scroll(ScrollSpec::default()).border_sides([1.0, 0.0, 0.0, 0.0], t.rule)).child(footer))
}
pub(super) fn view(s: &State, reduced: bool) -> El {
    let w = &s.plugins.calendar_view; let t = s.preferences.theme();
    let mut out = col().key("calendar-workspace").grow(1.0).min_w(0.0).h_full().padding(1.0).fill(t.surface).radius(14.0).clip_rounded(14.0).border(1.0, t.rule)
        .on_layout(|s: &mut State, [_, _, width, _]| s.plugins.calendar_view.timeline_width = width - 2.0).child(toolbar(s));
    out = out.child(crate::calendar_collection::status(s));
    if let Some(e) = &w.error { out = out.child(muted(s, format!("{e}{}", if w.report.is_some() { " Showing the last collected report." } else { "" })).key("calendar-error").role("alert").color(t.danger).padding(13.0).mx(20.0).my(12.0).radius(8.0).border(1.0, t.rule)); }
    if allowed(s) && let Some(r) = &w.report { out = out.child(presentation::timeline(s, r)); }
    else if allowed(s) && (w.busy || collecting(s)) { out = out.child(loading(s, reduced)); }
    else {
        out = out.child(col().key("calendar-empty").role("status").w_full().grow(1.0).min_h(0.0).padding(40.0).gap(14.0).center()
            .child(crate::shell::icon(s, "CalendarRange", 32.0, t.ink))
            .child(text(if w.busy { "Loading calendar…" } else if w.refreshing { "Collecting activity…" } else { "No calendar report" }).font(TextStyle::new(18.0, 600.0)).color(t.text))
            .child(muted(s, if !allowed(s) { "Enable available Calendar in Plugins to explore reports." } else { "Refresh to collect activity for this range." }).max_w(460.0)));
    }
    out
}
fn loading(s: &State, reduced: bool) -> El {
    let w = &s.plugins.calendar_view; let t = s.preferences.theme();
    let collecting = collecting(s);
    let mut footer = row().w_full().min_h(48.0).px(20.0).gap(10.0).center_y().border_sides([1.0, 0.0, 0.0, 0.0], t.rule)
        .child(muted(s, if collecting { "Collecting retained activity" } else { "Loading report" }).grow(1.0));
    if !reduced { footer = footer.child(button(s, "calendar-loom-pause", if w.loom.paused() { "Resume animation" } else { "Pause animation" }, Some(if w.loom.paused() { "Play" } else { "Pause" }), false, |s, tx| s.plugins.calendar_view.loom.toggle(tx.t()))); }
    let copy = col().w_full().max_w(400.0).gap(14.0)
        .child(crate::shell::icon(s, "Brand", 38.0, t.ink))
        .child(text(if collecting { "COLLECTING ACTIVITY" } else { "LOADING REPORT" }).font(font(9.0).tracking(1.5)).color(t.ink))
        .child(text(if collecting { "Building calendar" } else { "Loading calendar" }).font(TextStyle::new(28.0, 500.0)).color(t.text).w_full().wrap())
        .child(muted(s, if collecting { "Reading session history and Git commits for the selected dates." } else if w.saved.is_some() { "Opening the saved report." } else { "Checking for a saved report." }).max_w(340.0))
        .child(muted(s, "You can keep using threads while this runs.").font(font(10.0)).mt(8.0));
    let mut days = col().gap(26.0).pin(None, Some(80.0), Some(26.0), None).a11y_hidden();
    if let Some(request) = &w.request && let (Ok(from), Ok(to)) = (date(&request.from), date(&request.to)) {
        for day in 0..=(to - from).num_days().clamp(0, 6) { days = days.child(muted(s, (from + chrono::Duration::days(day)).format("%a").to_string()).font(font(8.0))); }
    }
    el().key("calendar-loading").role("region").label("Calendar loading").w_full().grow(1.0).min_h(300.0)
        .child(crate::loading_loom::background(s, false, reduced))
        .child(col().w_full().h_full()
            .child(el().w_full().grow(1.0).min_h(0.0).padding(40.0).center_y().child(copy.role("status")))
            .child(footer))
        .child(days)
}
fn repository_detail(s: &State, r: &Report, project: usize, day: usize) -> El {
    let t=s.preferences.theme();let p=&r.data.projects[project];
    let evidence=r.data.repository_activity.as_ref().and_then(|rows|rows.iter().find(|row|row.directory==p.directory)).and_then(|row|row.days.get(day)).filter(|day|day.available);
    let mut body=col().w_full().padding(22.0).gap(10.0);
    if let Some(v)=evidence {
        body=body.child(label(s,format!("{} commits · {} unique files",v.commits,v.files.map_or("Unavailable".into(),|n|n.to_string())),12.0));
        let stats=if v.commits==0.0 {Some(Diff {added:0.0,deleted:0.0,binary:0.0})}else{v.added.zip(v.deleted).filter(|_|v.missing_stats!=Some(v.commits)).map(|(added,deleted)|Diff {added,deleted,binary:v.binary.unwrap_or(0.0)})};
        body=body.child(diff(s,stats.as_ref())).child(muted(s,format!("{} commits have unavailable line statistics.",v.missing_stats.map_or("Unknown number of".into(),|n|n.to_string()))));
    }else{body=body.child(muted(s,"Git evidence unavailable (not zero)."));}
    body=body.child(muted(s,"All retained repository commits by local committer date, including commits without a session link. Line totals are textual diff lines, not necessarily code."));
    el().key("calendar-repository-dialog").role("dialog").label("Repository evidence details").absolute(0.0,0.0).w_full().h_full().padding(20.0).center().fill(crate::appearance::hex("#000000").alpha(0.53)).focus_return(format!("calendar-repository-{project}-{day}")).modal_tx(true,|s:&mut State,_|s.plugins.calendar_view.repository_selected=None)
        .child(col().w_full().max_w(680.0).radius(14.0).fill(t.surface).border(1.0,t.rule)
            .child(row().w_full().padding(22.0).gap(16.0).center_y().border_sides([0.0,0.0,1.0,0.0],t.rule)
                .child(label(s,format!("{} · {}",p.name,display_clock(r.data.dates[day],&r.data.timezone,"%a, %b %-d")),19.0).grow(1.0).min_w(0.0))
                .child(tool(s,"calendar-repository-close","Close repository details","X",|s,_|s.plugins.calendar_view.repository_selected=None)))
            .child(body))
}
pub(super) fn overlays(s: &State) -> El {
    if !s.plugins.visible || !s.plugins.calendar_view.visible {return el();}
    let w=&s.plugins.calendar_view;
    let mut out=el().absolute(0.0,0.0).w_full().h_full();
    if !w.settings && w.selected.is_none() && w.repository_selected.is_none()
        && let Some(p)=w.preview.as_ref().filter(|p|p.visible) && let Some(r)=&w.report && let Some(card)=event_card(s,r,p.index) {out=out.child(card);}
    if w.settings {out=out.child(settings(s));}
    if let Some((r,b,session))=w.report.as_ref().and_then(|r|w.selected.and_then(|i|r.data.blocks.get(i)).and_then(|b|r.data.sessions.iter().find(|session|session.id==b.session).map(|session|(r,b,session)))) {out=out.child(detail(s,r,b,session));}
    if let Some((r,(project,day)))=w.report.as_ref().zip(w.repository_selected).filter(|(r,(project,day))|*project<r.data.projects.len()&&*day<r.data.dates.len()) {out=out.child(repository_detail(s,r,project,day));}
    out
}
