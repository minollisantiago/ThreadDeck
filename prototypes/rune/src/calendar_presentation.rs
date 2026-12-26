//! Calendar paint and report summaries. Never infer fresh work or collect data.
use super::*;
use rune::{el, text};
const HOUR: f32 = 52.0;
pub(super) fn font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.55) }
pub(super) fn label(s: &State, value: impl Into<String>, size: f32) -> El { text(value.into()).selectable(true).font(font(size)).color(s.preferences.theme().text).w_full().wrap() }
pub(super) fn muted(s: &State, value: impl Into<String>) -> El { label(s, value, 11.0).font(TextStyle::new(11.0, 400.0).lh(17.6)).color(s.preferences.theme().muted) }
fn heading(s: &State, value: impl Into<String>) -> El { label(s, value, 12.0).font(TextStyle::new(12.0, 600.0).lh(18.6)).mb(12.0) }
pub(super) fn hours(value: f64) -> String { let m = (value * 60.0).round() as u64; format!("{}h {}m", m / 60, m % 60) }
pub(super) fn compact(value: f64) -> String {
    let (n, suffix) = if value >= 1e9 { (value/1e9, "B") } else if value >= 1e6 { (value/1e6, "M") } else if value >= 1e3 { (value/1e3, "K") } else { return format!("{value:.0}"); };
    format!("{}{suffix}", format!("{n:.1}").trim_end_matches('0').trim_end_matches('.'))
}
fn amount(value: Option<f64>) -> String { value.map(compact).unwrap_or_else(|| "Unavailable".into()) }
pub(super) fn tokens(u: Option<&Usage>) -> String { u.filter(|u| u.recorded > 0.0).map_or("Unavailable".into(), |u| format!("{} tokens{}", compact(u.total), if u.missing > 0.0 { " · partial" } else { "" })) }
pub(super) fn project_color(s: &State, value: &str) -> rune::Color {
    if value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit()) { crate::appearance::hex(value) } else { s.preferences.theme().accent }
}
// Rune channels are linear. Choose the higher WCAG contrast against the
// project fill and tint the alternate band away from the chosen text color.
fn event_colors(fill: rune::Color) -> (rune::Color, rune::Color) {
    let luminance = 0.2126 * fill.r + 0.7152 * fill.g + 0.0722 * fill.b;
    let (ink, tint) = if (luminance + 0.05).powi(2) >= 0.0525 {
        (rune::Color::BLACK, rune::Color::WHITE)
    } else { (rune::Color::WHITE, rune::Color::BLACK) };
    (ink, crate::appearance::mix(fill, tint, 0.65))
}
#[test]
fn both_event_bands_meet_small_text_contrast() {
    let lum = |c: rune::Color| 0.2126*c.r + 0.7152*c.g + 0.0722*c.b + 0.05;
    for value in ["#9ccfbd", "#192353", "#757575", "#767676", "#ffffff", "#000000", "#f5a0ba"] {
        let fill = crate::appearance::hex(value);
        let (ink, stripe) = event_colors(fill);
        for bg in [fill, stripe] { assert!(lum(bg).max(lum(ink))/lum(bg).min(lum(ink)) >= 4.5, "{value}"); }
    }
}
fn day(value: i64, zone: &str, format: &str) -> String { chrono::DateTime::from_timestamp_millis(value).unwrap().with_timezone(&zone.parse::<chrono_tz::Tz>().unwrap()).format(format).to_string() }
pub(super) fn select(s: &mut State, index: usize, trigger: String, tx: &mut Tx) {
    s.plugins.calendar_view.selected = Some(index); s.plugins.calendar_view.source_details = false;
    s.plugins.calendar_view.detail_return = trigger; tx.focus("calendar-detail-close", true);
}
pub(super) fn copy_link(s: &mut State, tx: &mut Tx) {
    if let Some(r) = &s.plugins.calendar_view.report {
        let id = r.id.clone();
        tx.copy_then(format!("http://127.0.0.1:{}/?calendar-report={}", s.port, r.id), move |s: &mut State, result, _| {
            if s.plugins.calendar_view.report.as_ref().is_some_and(|r| r.id == id) {
                match result { Ok(()) => s.plugins.calendar_view.feedback = Some("Report link copied. Opens this exact local snapshot.".into()), Err(e) => s.plugins.calendar_view.error = Some(format!("Could not copy report link: {e}")) }
            }
        });
    }
}
pub(super) fn timeline(s: &State, r: &Report) -> El {
    let w = &s.plugins.calendar_view; let d = &r.data; let t = s.preferences.theme();
    let day_width = ((w.timeline_width-48.0)/d.dates.len() as f32).max(100.0); let width = 48.0+day_width*d.dates.len() as f32;
    let today = Utc::now().with_timezone(&d.timezone.parse::<chrono_tz::Tz>().unwrap()).date_naive();
    let mut header = row().w(width).h(54.0).child(el().w(48.0).h_full().border_sides([0.0, 0.0, 1.0, 0.0], t.rule));
    let mut times = el().w(48.0).h(24.0*HOUR).fill(t.surface);
    for hour in 0..24 { times = times.child(el().absolute(0.0, hour as f32*HOUR+5.0).w(48.0).center().child(text(format!("{hour:02}:00")).font(font(9.0)).color(t.muted))); }
    let mut columns = row().w(width).h(24.0*HOUR).child(times); let mut shown = 0;
    for (index, date) in d.dates.iter().enumerate() {
        let local = chrono::DateTime::from_timestamp_millis(*date).unwrap().with_timezone(&d.timezone.parse::<chrono_tz::Tz>().unwrap()).date_naive();
        let activity = if w.filter.is_some() { format!("{} sessions", d.blocks.iter().filter(|b| b.day == index).filter_map(|b| d.sessions.iter().find(|session| session.id == b.session)).filter(|session| w.filter.as_deref() == Some(session.project_directory.as_deref().unwrap_or(&session.directory))).map(|session| &session.id).collect::<HashSet<_>>().len()) } else { hours(d.daily[index]) };
        header = header.child(col().key(format!("calendar-day-heading-{index}")).w(day_width).h_full().px(9.0).py(8.0).gap(4.0).items_start()
            .fill(if local == today { crate::appearance::mix(t.accent, t.surface, 0.1) } else { t.surface }).border_sides([0.0, 0.0, 1.0, 1.0], t.rule)
            .child(if local == today { el().absolute(0.0,52.0).w_full().h(2.0).fill(t.accent).a11y_hidden() } else { el().absolute(0.0,0.0).size(0.0,0.0) })
            .child(text(day(*date, &d.timezone, "%a %-d")).font(font(12.0)).color(t.text))
            .child(text(if local == today { "Today".into() } else if local > today { "Upcoming".into() } else { activity }).font(font(10.0)).color(if local == today { t.ink } else { t.muted })));
        let mut column = el().key(format!("calendar-day-{index}")).label(day(*date, &d.timezone, "%Y-%m-%d")).w(day_width).h(24.0*HOUR).border_sides([0.0, 0.0, 0.0, 1.0], t.rule);
        for hour in 0..24 { column = column.child(el().absolute(0.0, (hour+1) as f32*HOUR-1.0).w_full().h(1.0).fill(t.rule).a11y_hidden()); }
        for (i, b) in d.blocks.iter().enumerate().filter(|(_, b)| b.day == index) {
            let session = d.sessions.iter().find(|session| session.id == b.session).unwrap();
            if w.filter.as_deref().is_some_and(|f| session.project_directory.as_deref().unwrap_or(&session.directory) != f) { continue; } shown += 1;
            let x = (b.lane/b.lanes) as f32*(day_width-1.0)+3.0; let y = b.minute as f32/60.0*HOUR;
            let height = ((b.duration.max(28.0)/60.0) as f32*HOUR).min((24.0*HOUR-y).max(28.0/60.0*HOUR)); let bw = ((day_width-1.0)/b.lanes as f32-4.0).max(1.0);
            let color = project_color(s, &session._color); let unlinked = session.commits.is_empty(); let trigger = format!("calendar-block-{i}");
            let (ink, band) = event_colors(color);
            let help = format!("{} · {}\n{} to {} · {}\n{}\n{}\n{}\n{}", session.title, session.project, clock(b.start, &d.timezone), clock(b.end, &d.timezone), if b.duration == 0.0 { "Duration unknown".into() } else { hours(b.duration/60.0) }, tokens(b.usage.as_ref()), session.status, session.prompt, session.outcome);
            let mut block = el().key(&trigger).role("button").label(&help).focusable(true).absolute(x, y).size(bw, height).radius(8.0).clip_rounded(8.0)
                .on_hover_change(move |s:&mut State, inside, tx| document::preview_event(s,i,inside,false,tx))
                .on_focus_change(move |s:&mut State, inside, tx| document::preview_event(s,i,inside && tx.focus_visible(),true,tx))
                .on_key(move |s:&mut State,event,tx| {
                    if event.key==rune::Key::Enter && event.mods==Default::default() {
                        if !tx.key_repeat() { select(s,i,format!("calendar-block-{i}"),tx); }
                        return true;
                    }
                    false
                })
                .fill(color).hover_border(ink.alpha(0.4)).border(1.0, rune::Color::TRANSPARENT).focus_ring(2.0, 1.0, t.ink).center();
            if unlinked {
                // Clipped diagonal bands carry the same no-linked-commit meaning
                // as Electron. Visual minimum height never changes evidence.
                for stripe in -((height/14.0) as i32+2)..((bw/14.0) as i32+3) {
                    block = block.child(el().absolute(stripe as f32*19.8, -height).size(7.0, height*3.0).rotate(std::f32::consts::FRAC_PI_4).fill(band).a11y_hidden().inert());
                }
            }
            let mut content = col().w((bw-10.0).max(1.0)).gap(4.0).a11y_hidden()
                .opacity(if w.fits.get(&i).copied().unwrap_or(false) { 1.0 } else { 0.0 })
                .child(text(&session.title).font(TextStyle::new(11.0, 700.0).lh(15.4)).color(ink).w_full().wrap())
                .child(text(format!("{} · {}", day(b.start, &d.timezone, "%-I:%M %p"), session.project)).font(font(9.0)).color(ink).w_full().wrap());
            if b.duration > 90.0 { content = content.child(text(b.usage.as_ref().filter(|u| u.recorded > 0.0).map_or("Tokens unavailable".into(), |u| format!("{} tokens",compact(u.total)))).font(font(9.0)).color(ink).w_full().wrap()); }
            content = content.on_layout(move |s: &mut State, bounds| { s.plugins.calendar_view.fits.insert(i, bounds[3] <= height-10.0); });
            column = column.child(block.child(content).on_press(move |s: &mut State, tx: &mut Tx| select(s, i, trigger.clone(), tx)));
        }
        columns = columns.child(column);
    }
    let offsets = w.scrolls.get(&serde_json::to_string(&r.request).unwrap()).cloned(); let vertical = offsets.clone();
    let mut out = col().key("calendar-timeline-host").w_full().grow(1.0).min_h(0.0)
        .child(col().key("calendar-days").role("region").label("Scrollable reporting days").focusable(true).focus_ring(2.0, 1.0, t.ink).w_full().grow(1.0).min_h(0.0).scroll_x()
            .on_scroll_offset(move |pos| { if let Some(offsets) = &offsets { offsets.set([pos.offset[0], offsets.get()[1]]); } })
            .child(col().w(width).h_full().child(header).child(col().key("calendar-timeline").role("region").label("Scrollable recorded activity hours").focusable(true).focus_ring(2.0, 1.0, t.ink).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default())
                .on_scroll_offset(move |pos| { if let Some(offsets) = &vertical { offsets.set([offsets.get()[0], pos.offset[1]]); } }).child(columns))));
    if shown == 0 { out = out.child(muted(s, "No recorded activity in this selection. Check coverage before interpreting this as an empty period.").key("calendar-empty").padding(12.0)); } out
}
fn section() -> El { col().w_full().mt(20.0).pt(19.0) }
fn ruled(s: &State) -> El { section().border_sides([1.0, 0.0, 0.0, 0.0], s.preferences.theme().rule) }
fn bars(s: &State, r: &Report, token: bool) -> El {
    let d = &r.data; let t = s.preferences.theme(); let max = if token { d.daily_usage.as_ref().map_or(1.0, |rows| rows.iter().filter(|u| u.recorded > 0.0).map(|u| u.total).fold(1.0, f64::max)) } else { d.daily.iter().copied().fold(1.0, f64::max) };
    let mut bars = row().w_full().h(88.0).items_end();
    let today = Utc::now().with_timezone(&d.timezone.parse::<chrono_tz::Tz>().unwrap()).format("%Y-%m-%d").to_string();
    let color = if token { crate::appearance::hex("#b1a7f2") } else { t.accent };
    for (i, stamp) in d.dates.iter().enumerate() {
        let usage = d.daily_usage.as_ref().and_then(|rows| rows.get(i)).filter(|u| u.recorded > 0.0);
        let value = if token { usage.map_or(0.0, |u| u.total) } else { d.daily[i] };
        let date = day(*stamp, &d.timezone, "%Y-%m-%d");
        let info = format!("{date} · {}", if date > today { "Upcoming".into() } else if token { tokens(usage) } else { hours(value) });
        let fill = if value == 0.0 { t.rule } else if today == date { color } else { color.alpha(0.55) };
        let bar = if token && usage.is_none() && date <= today { text("—").font(font(11.0)).color(t.muted) } else {
            el().w(31.0).h((value/max*63.0).max(2.0) as f32).corners([4.0,4.0,2.0,2.0]).fill(fill).a11y_hidden()
        };
        bars = bars.child(col().key(format!("calendar-{}-bar-{i}", if token { "token" } else { "activity" })).label(&info).help(info).grow(1.0).min_w(0.0).gap(9.0).items_center()
            .child(bar).child(text(day(*stamp, &d.timezone, "%a")).font(font(11.0)).color(if today == date { t.ink } else { t.muted })));
    } bars
}
fn stat(s: &State, name: &str, value: String) -> El { row().w_full().gap(12.0).py(5.0).center_y().child(label(s, name, 11.0).grow(1.0).min_w(0.0)).child(text(value).font(font(10.0)).color(s.preferences.theme().text)) }
fn disclosure(s: &State, key: &str, title: &str, open: bool, callback: impl Fn(&mut State) + 'static) -> El {
    let t = s.preferences.theme(); row().key(key).role("button").label(title).expanded(open).focusable(true).w_full().min_h(24.0).gap(5.0).center_y().focus_ring(2.0, 2.0, t.ink)
        .child(crate::shell::icon(s, if open { "ChevronDown" } else { "ChevronRight" }, 10.0, t.text)).child(text(title).font(font(11.0)).color(t.text)).on_press(callback)
}
fn duration(value: f64) -> String {
    let m = (value * 60.0).round() as u64;
    if m < 60 { format!("{m}m") } else { format!("{}h {:02}m", m/60, m%60) }
}
fn token_total(usage: Option<&Usage>) -> String {
    usage.filter(|u| u.recorded > 0.0).map_or_else(|| "—".into(), |u| compact(u.total))
}
fn breakdown(s: &State, r: &Report, token: bool) -> El {
    let w = &s.plugins.calendar_view; let t = s.preferences.theme();
    let mut projects = col().w_full().child(bars(s,r,token));
    if !r.data.projects.is_empty() {
        projects = projects.child(text("By project").role("heading")
            .font(TextStyle::new(11.0, 600.0).lh(17.0)).color(t.muted).mt(24.0).mb(8.0));
    }
    let mut ordered: Vec<_> = r.data.projects.iter().enumerate().map(|(i,p)| {
        let value = if token { p.usage.as_ref().filter(|u|u.recorded > 0.0).map_or(0.0,|u|u.total) } else { p.hours };
        (i,p,value)
    }).collect();
    ordered.sort_by(|a,b|b.2.total_cmp(&a.2));
    let max = ordered.first().map_or(0.0,|row|row.2);
    for (i,p,value) in ordered {
        let directory = p.directory.clone(); let active = w.filter.as_ref() == Some(&directory);
        let hue = project_color(s, &p._color);
        let ink = if active { t.ink } else { t.text };
        let formatted = if token { token_total(p.usage.as_ref()) } else { duration(value) };
        let key = if token { format!("calendar-token-project-{i}") } else { format!("calendar-summary-project-{i}") };
        let width = if value > 0.0 { (100.0 * value/max).max(3.0) as f32 } else { 0.0 };
        projects = projects.child(row().key(key).role("button").label(format!("{} · {formatted}",p.name)).checked(active).focusable(true).w_full().h(32.0).gap(10.0).center_y().radius(5.0).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
            .child(el().size(8.0,8.0).radius(2.0).fill(hue))
            .child(text(&p.name).font(font(12.0)).color(ink).grow(1.0).min_w(0.0).truncate())
            .child(row().w(100.0).h(5.0).radius(3.0).fill(t.rule).child(el().size(width,5.0).radius(3.0).fill(hue)))
            .child(row().w(60.0).justify_end().child(text(formatted).font(font(12.0)).color(ink)))
            .on_press(move |s: &mut State| { let w = &mut s.plugins.calendar_view; w.filter = if w.filter.as_ref() == Some(&directory) { None } else { Some(directory.clone()) }; }));
    }
    projects
}
fn commit_count(d:&Data, directory:Option<&str>) -> (String,bool) {
    let mut total = None; let mut partial = false;
    for p in d.projects.iter().filter(|p|directory.is_none_or(|dir|dir == p.directory)) {
        let repo = d.repository_activity.as_ref().and_then(|rows|rows.iter().find(|r|r.directory == p.directory));
        for i in 0..d.dates.len() {
            match repo.and_then(|r|r.days.get(i)).filter(|v|v.available) {
                Some(v) => *total.get_or_insert(0.0) += v.commits,
                None => partial = true,
            }
        }
    }
    (total.map_or_else(||"—".into(),compact),partial && total.is_some())
}
fn heatmap(s:&State, d:&Data) -> El {
    let t = s.preferences.theme();
    let max = d.repository_activity.as_ref().map_or(1.0, |rows| rows.iter().flat_map(|r| &r.days).map(|d| d.commits).fold(1.0, f64::max));
    let mut table = col().key("calendar-repository-table").role("table").label("Repository commits by reporting day").w_full().gap(5.0);
    let mut header = row().role("row").w_full().gap(5.0).child(el().grow(1.0).min_w(70.0));
    for stamp in &d.dates { header = header.child(el().role("columnheader").w(22.0).center().child(text(day(*stamp, &d.timezone, "%-d")).font(font(11.0)).color(t.muted))); }
    table = table.child(header.child(el().w(30.0)));
    let mut visible = false;
    for (i, p) in d.projects.iter().enumerate() {
        let repo = d.repository_activity.as_ref().and_then(|rows| rows.iter().find(|v| v.directory == p.directory));
        let (total, partial) = commit_count(d,Some(&p.directory));
        if !partial && total == "0" { continue; }
        visible = true;
        let mut cells = row().role("row").w_full().gap(5.0).center_y().child(text(&p.name).font(font(11.0)).color(t.text).role("rowheader").grow(1.0).min_w(70.0).truncate());
        for (j, stamp) in d.dates.iter().enumerate() {
            let available = repo.and_then(|r| r.days.get(j)).filter(|day| day.available);
            let help = available.map_or_else(|| "Git evidence unavailable (not zero)".into(), |v| format!("{} commits · files {} · added {} · deleted {} · binary {} · missing stats {}. Repository totals, not confirmed session linkage.", v.commits, amount(v.files), amount(v.added), amount(v.deleted), amount(v.binary), amount(v.missing_stats)));
            cells = cells.child(el().key(format!("calendar-repository-{i}-{j}")).role("cell").label(format!("{} · {} · {help}", p.name, day(*stamp, &d.timezone, "%Y-%m-%d"))).help(help).focusable(true).focus_ring(2.0, 1.0, t.ink).size(22.0, 20.0).center().radius(4.0)
                .fill(available.map_or(t.row, |v| crate::appearance::mix(crate::appearance::hex("#36b775"), t.row, if v.commits > 0.0 { (0.2+v.commits/max*0.8) as f32 } else { 0.0 })))
                .child(text(if available.is_none() { "—" } else { "" }).font(font(10.0)).color(t.muted))
                .on_press(move |s:&mut State,tx:&mut Tx| {s.plugins.calendar_view.repository_selected=Some((i,j));tx.focus("calendar-repository-close",true);}));
        } table = table.child(cells.child(row().w(30.0).justify_end().child(text(total).font(font(11.0)).color(t.text))));
    }
    if visible { table } else { muted(s,"No commits in this range.") }
}
fn token_breakdown(s:&State,r:&Report,usage:Option<&Usage>) -> El {
    let w = &s.plugins.calendar_view;
    let mut token = breakdown(s,r,true);
    token = token.child(disclosure(s, "calendar-token-toggle", "Token usage breakdown", w.token_details, |s| s.plugins.calendar_view.token_details = !s.plugins.calendar_view.token_details).mt(14.0));
    if w.token_details {
        for (name, value) in [("Input", usage.and_then(|u| u.input)), ("Output", usage.and_then(|u| u.output)), ("Cache read", usage.and_then(|u| u.cache.as_ref()).map(|c| c.read)), ("Cache write", usage.and_then(|u| u.cache.as_ref()).map(|c| c.write)), ("Reasoning¹", usage.and_then(|u| u.reasoning))] { token = token.child(stat(s, name, if usage.is_some_and(|u| u.recorded > 0.0) { amount(value) } else { "Unavailable".into() })); }
        token = token.child(muted(s, "¹ Reasoning is reported separately; not added to total. Totals cover recorded calls only; unavailable sources are excluded."));
    }
    token
}
fn subagents(s: &State, d: &Data) -> El {
    let t = s.preferences.theme();
    let line = |name: &str, runs: String, calls: String, color: Option<rune::Color>| {
        let mut line = row().role("row").w_full().h(29.0).center_y().gap(8.0);
        if let Some(c) = color { line = line.child(el().size(8.0,8.0).radius(2.0).fill(c)); }
        line.child(text(name).font(font(11.0)).color(t.text).grow(1.0).min_w(0.0).truncate())
            .child(row().w(54.0).justify_end().child(text(runs).font(font(11.0)).color(t.text)))
            .child(row().w(100.0).justify_end().child(text(calls).font(font(11.0)).color(t.text)))
    };
    let runs = |u: &Usage| u.subagent_runs.map_or_else(||"—".into(),|n|n.to_string());
    let calls = |u: &Usage| u.delegated.map_or_else(||"—".into(),|n|n.to_string());
    let Some(total) = d.usage.as_ref().filter(|u|u.delegated.is_some() || u.subagent_runs.is_some()) else { return muted(s,"Subagent data unavailable."); };
    let mut table = col().w_full().role("table").label("Subagent activity by project")
        .child(line("Project","Runs".into(),"Model calls".into(),None));
    for p in &d.projects {
        if let Some(u) = p.usage.as_ref().filter(|u|u.delegated.unwrap_or_default()>0.0 || u.subagent_runs.unwrap_or_default()>0) {
            table = table.child(line(&p.name,runs(u),calls(u),Some(project_color(s,&p._color))));
        }
    }
    table.child(line("Total",runs(total),calls(total),None).border_sides([1.0,0.0,0.0,0.0],t.rule))
}

fn branch_tree(s:&State, d:&Data) -> El {
    let t=s.preferences.theme();
    let mut tree=col().key("calendar-branch-tree").w_full().gap(10.0);
    let branches=d.branches.as_deref().unwrap_or_default();
    if branches.is_empty() {tree=tree.child(muted(s,if d.branches.is_none(){"Historical branch evidence unavailable."}else{"No recorded branches."}));}
    let mut seen=HashSet::new();
    for b in branches {
        if !seen.insert(&b.project) {continue;}
        let hue=d.projects.iter().find(|p|p.name==b.project).map_or(t.accent,|p|project_color(s,&p._color));
        let mut group=col().w_full().child(row().w_full().h(29.0).center_y().gap(10.0)
            .child(el().size(10.0,10.0).radius(5.0).fill(hue))
            .child(text(&b.project).font(font(12.0)).color(t.text).grow(1.0).min_w(0.0).truncate()));
        for branch in branches.iter().filter(|other|other.project==b.project) {
            group=group.child(row().w_full().h(29.0).center_y().gap(8.0).pl(36.0)
                .child(el().absolute(4.0,-15.0).size(1.0,30.0).fill(hue))
                .child(el().absolute(4.0,14.0).size(21.0,1.0).fill(hue))
                .child(el().absolute(22.0,11.0).size(7.0,7.0).radius(4.0).fill(t.surface).border(1.0,hue))
                .child(text(&branch.name).help(&branch.name).font(font(11.0)).color(t.text).grow(1.0).min_w(0.0).truncate())
                .child(symbol(1,t.muted)).child(text(branch.commits.to_string()).font(font(11.0)).color(t.muted)));
        }
        tree=tree.child(group);
    }
    if let Some(n)=d.unattributed_branch_commits.filter(|n|*n>0.0) {tree=tree.child(muted(s,format!("{n} linked commits with no confirmed historical branch. Counts are partial.")));}
    tree
}

const fn glyph(index:usize) -> rune::Icon {
    let (name,body)=match index {
        0 => ("Clock",r#"<g fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 2"/></g>"#),
        1 => ("Commit",r#"<g fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="4"/><path d="M2 12h6m8 0h6"/></g>"#),
        2 => ("Layers",r#"<path fill="none" stroke="currentColor" stroke-width="2" d="m2 7 10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5"/>"#),
        3 => ("Network",r#"<path fill="none" stroke="currentColor" stroke-width="2" d="M9 2h6v6H9zM2 16h6v6H2zM16 16h6v6h-6zM12 8v4M5 16v-4h14v4"/>"#),
        4 => ("Branch",r#"<g fill="none" stroke="currentColor" stroke-width="2"><path d="M6 2v13m0 0q12 0 12-6"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="6" r="3"/></g>"#),
        5 => ("Info",r#"<g fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7v2"/></g>"#),
        _ => ("Chart",r#"<path fill="none" stroke="currentColor" stroke-width="2" d="M5 21v-8M12 21V3M19 21V8"/>"#),
    };
    rune::Icon{name,view:24.0,body}
}
fn symbol(index:usize, tint:rune::Color) -> El {
    static ICONS:[rune::Icon;7]=[glyph(0),glyph(1),glyph(2),glyph(3),glyph(4),glyph(5),glyph(6)];
    rune::icon(&ICONS[index],15.0).color(tint).a11y_hidden()
}

pub(super) fn summary(s:&State,r:&Report) -> El {
    let t=s.preferences.theme(); let d=&r.data; let w=&s.plugins.calendar_view;
    let chosen=d.projects.iter().find(|p|Some(&p.directory)==w.filter.as_ref());
    let usage=chosen.map_or(d.usage.as_ref(),|p|p.usage.as_ref());
    let (commits,partial)=commit_count(d,chosen.map(|p|p.directory.as_str()));
    let this_week=Request::week(&d.timezone).is_ok_and(|req|req.from==r.request.from && req.to==r.request.to);
    let title=chosen.map_or(if this_week {"This week"} else {"Overview"}, |p|p.name.as_str());
    let mut dates=day(d.dates[0],&d.timezone,"%b %-d");
    if d.dates.len()>1 {dates.push_str(&format!(" – {}",day(*d.dates.last().unwrap(),&d.timezone,"%b %-d")));}
    let header=row().h(52.0).w_full().center_y().gap(9.0).border_sides([0.0,0.0,1.0,0.0],t.rule)
        .child(symbol(6,t.ink)).child(text(title).font(TextStyle::new(13.0,600.0)).color(t.text).grow(1.0).min_w(0.0).truncate())
        .child(text(dates).font(font(11.0)).color(t.muted));
    let metric=|title:&str,value:String,partial:bool| {
        let mut name=row().center_y().gap(5.0).child(text(title).font(font(11.0)).color(t.muted));
        if partial {name=name.child(text("Partial").font(font(10.0)).color(crate::appearance::hex("#f2be7e")));}
        col().grow(1.0).gap(5.0).child(name).child(text(value).font(font(20.0).tracking(-0.7)).color(t.text))
    };
    let totals=row().key("calendar-total").w_full().pt(22.0).pb(28.0).center_y().gap(12.0)
        .child(metric("Session time",duration(chosen.map_or(d.hours,|p|p.hours)),false))
        .child(el().size(1.0,46.0).fill(t.rule)).child(metric("Commits",commits,partial))
        .child(el().size(1.0,46.0).fill(t.rule)).child(metric("Tokens",token_total(usage),usage.is_some_and(|u|u.missing>0.0)));
    let agents=match d.usage.as_ref() {
        Some(Usage{subagent_runs:Some(n),..})=>format!("{n} {}",if *n==1 {"run"} else {"runs"}),
        Some(Usage{delegated:Some(n),..})=>format!("{n} calls"),
        _=>"—".into(),
    };
    let sections=[
        ("time","Session time",duration(d.hours),t.accent),
        ("commits","Commits",commit_count(d,None).0,crate::appearance::hex("#65d2a3")),
        ("tokens","Tokens",token_total(d.usage.as_ref()),crate::appearance::hex("#b1a7f2")),
        ("subagents","Subagents",agents,crate::appearance::hex("#88c1f2")),
        ("branches","Branches",d.branches.as_ref().map_or_else(||"—".into(),|rows|rows.len().to_string()),crate::appearance::hex("#91eff8")),
        ("details","Report details",String::new(),t.muted),
    ];
    let mut body=col().key("calendar-ribbons").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default());
    for (i,(key,name,value,hue)) in sections.into_iter().enumerate() {
        let open=w.ribbons[i];
        body=body.child(row().key(format!("calendar-ribbon-{key}")).role("button").label(format!("{name} {value}")).expanded(open).focusable(true)
            .w_full().h(48.0).center_y().gap(9.0).border_sides([1.0,0.0,0.0,0.0],t.rule).hover_fill(t.row).focus_ring(2.0,-2.0,t.ink)
            .child(symbol(i,if open {hue} else {t.muted}))
            .child(text(name).font(TextStyle::new(12.0,600.0)).color(if i==5 {t.muted} else {t.text}).grow(1.0))
            .child(text(value).font(font(12.0)).color(t.muted))
            .child(crate::shell::icon(s,if open {"ChevronDown"} else {"ChevronRight"},14.0,t.muted))
            .on_press(move |s:&mut State|s.plugins.calendar_view.ribbons[i]=!open));
        if open {
            let content=match i {
                0=>breakdown(s,r,false),1=>heatmap(s,d),2=>token_breakdown(s,r,usage),
                3=>subagents(s,d),4=>branch_tree(s,d),_=>report_details(s,d),
            };
            body=body.child(col().w_full().pt(20.0).pb(24.0).child(content));
        }
    }
    col().key("calendar-summary").w_full().h_full().child(header).child(totals).child(body)
}

fn report_details(s:&State,d:&Data) -> El {
    let t=s.preferences.theme(); let w=&s.plugins.calendar_view; let usage=d.usage.as_ref();
    let mut out=col().w_full().child(muted(s,"Session time estimates agent activity, not human work. Overlaps count once. The top totals follow the selected project. Charts cover all projects. Runs count distinct subagent sessions with model activity. Delegated calls count once in parent token totals."));
    let no_linked: Vec<_> = d.sessions.iter().filter(|session| session.commits.is_empty()).collect();
    let completed: Vec<_> = no_linked.iter().filter(|session| !["Active", "No final", "Git"].iter().any(|prefix| session.status.starts_with(prefix))).collect();
    let session_link = |index: usize, key: String, value: &str| {
        let trigger = key.clone(); el().key(key).role("button").label(value).focusable(true).w_full().py(6.0).focus_ring(2.0, 2.0, t.ink).child(label(s, value, 11.0).color(t.ink))
            .on_press(move |s: &mut State, tx: &mut Tx| select(s, index, trigger.clone(), tx))
    };
    let mut unlinked = ruled(s).child(heading(s, format!("No linked commits · {} with final responses", completed.len()))).child(muted(s, "Research and planning can succeed without commits. Striped grid blocks indicate evidence, not failure."));
    for (i, session) in completed.iter().enumerate() { if let Some(index) = d.blocks.iter().position(|b| b.session == session.id) { unlinked = unlinked.child(session_link(index, format!("calendar-summary-session-{i}"), &session.title)); } }
    if no_linked.len() > completed.len() { unlinked = unlinked.child(muted(s, format!("{} other sessions: active status, unavailable Git, or no recorded final response. Inspect their blocks.", no_linked.len()-completed.len()))); }
    out = out.child(unlinked);
    let mut report = ruled(s).child(heading(s, "Activity report")); for line in &d.summary.lines { report = report.child(muted(s, line).mb(8.0)); } out = out.child(report);
    if !d.summary.followups.is_empty() {
        let mut followups = ruled(s).child(heading(s, "Evidence-based follow-ups"));
        for (i, f) in d.summary.followups.iter().enumerate() { followups = followups.child(if let Some(index) = d.blocks.iter().position(|b| b.session == f.id) { session_link(index, format!("calendar-summary-followup-{i}"), &f.text) } else { muted(s, &f.text) }); } out = out.child(followups);
    }
    let mut coverage = ruled(s).child(disclosure(s, "calendar-coverage-toggle", "Coverage and timing", w.coverage_details, |s| s.plugins.calendar_view.coverage_details = !s.plugins.calendar_view.coverage_details));
    if w.coverage_details {
        coverage = coverage.child(muted(s, format!("Split at gaps longer than 30 minutes; clipped to the selected local dates and split visually at midnight. Today includes only activity collected so far. Minimum block height never adds time. Isolated events have unknown duration.\n{}\n{}", d.method, d.notes.join("\n"))).key("calendar-coverage"));
        if let Some(inventory) = &d.inventory { for p in inventory { coverage = coverage.child(muted(s, format!("{}: {} retained sessions examined; {} represented subagents excluded.", p.project, p.sessions, amount(p.excluded_subagents)))); } }
        coverage = coverage.child(muted(s, format!("{} Git commits without a confirmed session link. Possible matches are not confirmed.\n{}", amount(d.possible_commits), usage.map_or(String::new(), |u| format!("Token coverage: {} calls without usage.", u.missing)))));
    }
    out = out.child(coverage).child(ruled(s).child(document::button(s, "calendar-copy-link", "Copy report link", Some("Copy"), true, copy_link)));
    if let Some(feedback) = &w.feedback { out = out.child(muted(s, feedback).key("calendar-feedback").role("status").mt(8.0)); }
    out
}
