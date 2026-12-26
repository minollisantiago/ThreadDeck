//! Narrow first-party Calendar client. `read` and `saved` are HTTP POSTs but
//! never request collection. No invented listing, deletion or capability API.
use crate::{State, client};
use chrono::{Datelike, Duration, NaiveDate, Utc};
use rune::{El, Latest, ScrollSpec, TextEdit, TextStyle, Tx, col, row, text_input};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
#[path = "calendar_presentation.rs"] mod presentation;
#[path = "calendar_document.rs"] mod document;
#[path = "calendar_dates.rs"] mod dates;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request { pub from: String, pub to: String, pub timezone: String, #[serde(default)] pub projects: Vec<String> }
fn date(value: &str) -> Result<NaiveDate, String> {
    let d = NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| "Use a valid YYYY-MM-DD date")?;
    if d.format("%Y-%m-%d").to_string() != value { return Err("Use a valid YYYY-MM-DD date".into()); } Ok(d)
}
impl Request {
    pub(crate) fn validate(&self) -> Result<(), String> {
        let days = (date(&self.to)? - date(&self.from)?).num_days();
        if !(0..=6).contains(&days) { return Err("Choose 1–7 inclusive calendar days".into()); }
        if self.timezone.len() > 100 || self.timezone.parse::<chrono_tz::Tz>().is_err() { return Err("Use an IANA timezone".into()); }
        if self.projects.len() > 100 || self.projects.iter().any(|p| p.is_empty() || p.chars().count() > 4096) { return Err("Invalid reporting projects".into()); } Ok(())
    }
    fn week(zone: &str) -> Result<Self, String> {
        let tz = zone.parse::<chrono_tz::Tz>().map_err(|_| "Use an IANA timezone")?;
        let today = Utc::now().with_timezone(&tz).date_naive();
        let from = today - Duration::days(today.weekday().num_days_from_sunday() as i64);
        Ok(Self { from: from.to_string(), to: (from + Duration::days(6)).to_string(), timezone: zone.into(), projects: vec![] })
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String, pub title: String, pub directory: String, pub project_directory: Option<String>, pub project: String,
    pub guild: String, pub thread: Option<String>, pub models: Vec<String>, pub prompt: String, pub outcome: String,
    pub status: String, #[serde(rename = "color")] _color: String, pub estimated_hours: f64, pub commits: Vec<Commit>, pub possible: Vec<Commit>, pub usage: Option<Usage>,
}
#[derive(Clone, Deserialize)] pub struct Diff { added: f64, deleted: f64, binary: f64 }
#[derive(Clone, Deserialize)] pub struct Commit { hash: String, subject: String, files: Vec<String>, stats: Option<Diff> }
#[derive(Clone, Deserialize)] pub struct Cache { read: f64, write: f64 }
#[derive(Clone, Deserialize)] pub struct Usage { total: f64, recorded: f64, missing: f64, input: Option<f64>, output: Option<f64>, reasoning: Option<f64>, cache: Option<Cache>, delegated: Option<f64>, #[serde(rename="subagentRuns")] subagent_runs: Option<u64> }
#[derive(Clone, Deserialize)] pub struct Project { name: String, directory: String, #[serde(rename = "color")] _color: String, hours: f64, sessions: f64, usage: Option<Usage> }
#[derive(Clone, Deserialize)] pub struct Block { session: String, day: usize, start: i64, end: i64, minute: f64, duration: f64, lane: f64, lanes: f64, usage: Option<Usage> }
#[derive(Clone, Deserialize)] pub struct Followup { id: String, text: String }
#[derive(Clone, Deserialize)] pub struct Summary { lines: Vec<String>, followups: Vec<Followup> }
#[derive(Clone, Deserialize)]
#[serde(rename_all="camelCase")]
struct RepositoryDay { available: bool, commits: f64, files: Option<f64>, added: Option<f64>, deleted: Option<f64>, binary: Option<f64>, missing_stats: Option<f64> }
#[derive(Clone, Deserialize)] struct Repository { directory: String, days: Vec<RepositoryDay> }
#[derive(Clone, Deserialize)] struct Branch { project: String, name: String, commits: f64 }
#[derive(Clone, Deserialize)]
#[serde(rename_all="camelCase")]
struct Coverage { project: String, sessions: f64, excluded_subagents: Option<f64> }
#[derive(Clone, Deserialize)] pub struct Data {
    week: String, timezone: String, hours: f64, daily: Vec<f64>, dates: Vec<i64>, projects: Vec<Project>, sessions: Vec<Session>, blocks: Vec<Block>,
    notes: Vec<String>, method: String, usage: Option<Usage>, summary: Summary,
    #[serde(rename="repositoryActivity")] repository_activity: Option<Vec<Repository>>,
    #[serde(rename="dailyUsage")] daily_usage: Option<Vec<Usage>>, branches: Option<Vec<Branch>>, inventory: Option<Vec<Coverage>>,
    #[serde(rename="unattributedBranchCommits")] unattributed_branch_commits: Option<f64>,
    #[serde(rename="possibleCommits")] possible_commits: Option<f64>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report { id: String, generated_at: i64, request: Request, data: Data }
#[derive(Clone, Deserialize)] pub struct Status { report: Option<Report>, refreshing: bool, error: Option<String> }
pub(crate) struct Loaded { pub status: Status, raw: Value }
fn valid_usage(value: Option<&Usage>) -> bool {
    value.is_none_or(|u| [Some(u.total),Some(u.recorded),Some(u.missing),u.input,u.output,u.reasoning,u.delegated].into_iter().flatten().all(|v|v>=0.0) && u.cache.as_ref().is_none_or(|c|c.read>=0.0 && c.write>=0.0))
}
fn valid_counts(d: &Data) -> bool {
    let commits=|values:&[Commit]|values.iter().all(|v|v.stats.as_ref().is_none_or(|s|s.added>=0.0 && s.deleted>=0.0 && s.binary>=0.0));
    valid_usage(d.usage.as_ref()) && d.projects.iter().all(|p|p.hours>=0.0 && p.sessions>=0.0 && valid_usage(p.usage.as_ref()))
        && d.sessions.iter().all(|s|s.estimated_hours>=0.0 && valid_usage(s.usage.as_ref()) && commits(&s.commits) && commits(&s.possible))
        && d.blocks.iter().all(|b|valid_usage(b.usage.as_ref()))
        && d.repository_activity.as_ref().is_none_or(|rows|rows.iter().all(|r|r.days.iter().all(|v|[Some(v.commits),v.files,v.added,v.deleted,v.binary,v.missing_stats].into_iter().flatten().all(|v|v>=0.0))))
        && d.daily_usage.as_ref().is_none_or(|rows|rows.iter().all(|u|valid_usage(Some(u))))
        && d.branches.as_ref().is_none_or(|rows|rows.iter().all(|b|b.commits>=0.0))
        && d.inventory.as_ref().is_none_or(|rows|rows.iter().all(|p|p.sessions>=0.0 && p.excluded_subagents.is_none_or(|v|v>=0.0)))
        && [d.possible_commits,d.unattributed_branch_commits].into_iter().flatten().all(|v|v>=0.0)
}
pub(crate) fn decode(raw: Value, request: &Request, saved: Option<&str>) -> Result<Loaded, String> {
    if !raw.get("report").is_some_and(|v| v.is_object() || v.is_null()) || !raw.get("error").is_some_and(|v| v.is_string() || v.is_null()) { return Err("Calendar status omitted report/error metadata".into()); }
    let status: Status = serde_json::from_value(raw.clone()).map_err(|e| format!("Invalid Calendar response: {e}"))?;
    if let Some(r) = &status.report {
        r.request.validate()?;
        let d = &r.data;
        let count = (date(&r.request.to)? - date(&r.request.from)?).num_days() as usize + 1;
        if uuid::Uuid::parse_str(&r.id).is_err() || r.generated_at <= 0 || saved.is_some_and(|id| id != r.id)
            || saved.is_none() && &r.request != request || d.week != r.request.from || d.timezone != r.request.timezone
            || d.dates.len() != count || d.daily.len() != count { return Err("Calendar returned a different report identity, timezone or range".into()); }
        let tz = d.timezone.parse::<chrono_tz::Tz>().map_err(|_| "Invalid report timezone")?;
        for (index, value) in d.dates.iter().enumerate() {
            let day = chrono::DateTime::from_timestamp_millis(*value).ok_or("Invalid report date")?.with_timezone(&tz).date_naive();
            if day != date(&r.request.from)? + Duration::days(index as i64) { return Err("Calendar date sequence does not match the reporting range".into()); }
        }
        let mut sessions = HashSet::new(); let mut projects = HashSet::new();
        if d.sessions.iter().any(|s| s.id.is_empty() || !sessions.insert(s.id.as_str())) || d.projects.iter().any(|p| p.directory.is_empty() || !projects.insert(p.directory.as_str()))
            || d.blocks.iter().any(|b| !sessions.contains(b.session.as_str()) || b.day >= count || b.end < b.start || b.duration < 0.0 || !(0.0..1440.0).contains(&b.minute) || b.lanes < 1.0 || b.lane < 0.0 || b.lane >= b.lanes || b.lane.fract()!=0.0 || b.lanes.fract()!=0.0)
            || d.daily.iter().any(|h| *h < 0.0) || d.hours < 0.0 || !valid_counts(d) { return Err("Invalid or ambiguous Calendar activity evidence".into()); }
        for b in &d.blocks {
            let start=chrono::DateTime::from_timestamp_millis(b.start).ok_or("Invalid activity start")?.with_timezone(&tz);
            let end=chrono::DateTime::from_timestamp_millis(b.end).ok_or("Invalid activity end")?.with_timezone(&tz);
            let day=date(&r.request.from)?+Duration::days(b.day as i64);
            if start.date_naive()!=day || !(end.date_naive()==day || end.date_naive()==day+Duration::days(1) && end.time()==chrono::NaiveTime::MIN) {return Err("Activity timestamps do not match their reporting day".into());}
        }
    } else if saved.is_some() { return Err("Saved Calendar report is missing".into()); }
    if saved.is_some() && status.refreshing { return Err("Saved snapshots cannot be collecting".into()); }
    Ok(Loaded { status, raw })
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadMode { Status, Browse, Force }

impl ReadMode {
    fn needs_refresh(self, status: &Status, now: chrono::DateTime<Utc>) -> bool {
        if status.refreshing || self == Self::Status { return false; }
        if self == Self::Force { return true; }
        if status.error.is_some() { return false; }
        let Some(report) = &status.report else { return true; };
        // Same cache lifetime as Electron's useCalendar, in the reporting timezone.
        let Ok(zone) = report.request.timezone.parse::<chrono_tz::Tz>() else { return false; };
        let today = now.with_timezone(&zone).date_naive().to_string();
        let ttl = if report.request.to >= today { Duration::minutes(2) } else { Duration::days(1) };
        now.timestamp_millis() - report.generated_at > ttl.num_milliseconds()
    }
}

pub struct Workspace {
    picking: Option<dates::Picker>,
    preview: Option<document::Preview>,
    read_mode: ReadMode,
    pub(crate) loom: crate::loading_loom::Motion,
    pub visible: bool, pub(crate) request: Option<Request>, pub(crate) report: Option<Report>, raw: Option<Value>, pub(crate) saved: Option<String>,
    from: TextEdit, to: TextEdit, zone: TextEdit, projects: TextEdit, saved_input: TextEdit,
    worker: Latest<Result<Loaded, String>>, pub(crate) busy: bool, pub(crate) refreshing: bool, error: Option<String>, next_poll: f64,
    filter: Option<String>, selected: Option<usize>, evidence: bool, feedback: Option<String>, detail_return: String, settings: bool,
    link: Latest<(String, usize, Result<client::Session, String>)>, linking: bool,
    timeline_restore: bool, timeline_width: f32, scrolls: std::collections::BTreeMap<String,std::rc::Rc<std::cell::Cell<[f32;2]>>>,
    validation: Option<(bool,String)>,
    token_details: bool, coverage_details: bool, source_details: bool,
    ribbons: [bool; 6],
    fits: std::collections::HashMap<usize, bool>,
    repository_selected: Option<(usize, usize)>,
    settings_advanced: bool,
}
impl Workspace {
    pub fn new() -> Self { Self { ribbons: [true,true,false,false,false,false], picking: None, preview: None, read_mode: ReadMode::Status, loom: Default::default(), visible: false, request: None, report: None, raw: None, saved: None, from: TextEdit::new(""), to: TextEdit::new(""), zone: TextEdit::new(""), projects: TextEdit::new(""), saved_input: TextEdit::new(""), worker: Latest::default(), busy: false, refreshing: false, error: None, next_poll: 0.0, filter: None, selected: None, evidence: false, feedback: None, detail_return: "calendar-read".into(), settings: false, link: Latest::default(), linking: false, timeline_restore: true, timeline_width: 980.0, scrolls: Default::default(), validation: None, token_details: false, coverage_details: false, source_details: false, fits: Default::default(), repository_selected: None, settings_advanced: false } }
    fn form(&mut self, r: &Request) { self.from = TextEdit::new(&r.from); self.to = TextEdit::new(&r.to); self.zone = TextEdit::new(&r.timezone); self.projects = TextEdit::new(r.projects.join("\n")); self.validation=None; }
}
pub(crate) fn allowed(s: &State) -> bool { s.plugins.calendar().is_some_and(|p| p.enabled && p.available) }
pub fn open(s: &mut State, tx: &mut Tx) {
    if !allowed(s) { return; }
    s.plugins.calendar_view.visible = true;
    s.plugins.calendar_view.timeline_restore = true;
    if s.plugins.calendar_view.request.is_none() {
        let zone = s.plugins.calendar().unwrap().timezone.clone();
        match Request::week(&zone) { Ok(r) => { s.plugins.calendar_view.form(&r); s.plugins.calendar_view.request = Some(r); }, Err(e) => s.plugins.calendar_view.error = Some(e) }
    }
    read(s, ReadMode::Browse); tx.focus("calendar-read", true);
}
fn read(s: &mut State, mode: ReadMode) {
    if s.demo || !allowed(s) || s.plugins.calendar_collection.dispatching { return; } let w = &mut s.plugins.calendar_view;
    if w.busy { return; } let Some(request) = w.request.clone() else { return; };
    let saved = w.saved.clone(); w.busy = true; w.error = None;
    w.read_mode = if saved.is_some() { ReadMode::Status } else { mode };
    w.worker.request((s.port, request, saved), |(port, request, saved)| {
        let (operation, input) = if let Some(id) = &saved { ("saved", json!({"id":id})) } else { ("read", json!(request)) };
        let raw = client::post_timeout(port, &format!("/api/plugins/calendar/{operation}"), &input, std::time::Duration::from_secs(15))?;
        decode(raw, &request, saved.as_deref())
    });
}
fn browse(s: &mut State, r: Request) { load_range(s, r, ReadMode::Browse); }
pub(crate) fn inspect_retained(s: &mut State, r: Request) { load_range(s, r, ReadMode::Status); }
fn load_range(s: &mut State, r: Request, mode: ReadMode) {
    if s.plugins.calendar_view.busy || s.plugins.calendar_collection.dispatching { return; }
    if let Err(e) = r.validate() { s.plugins.calendar_view.error = Some(e); return; }
    let w = &mut s.plugins.calendar_view; w.form(&r); w.request = Some(r); w.saved = None; w.report = None; w.raw = None; w.selected = None; w.repository_selected = None; w.filter = None; w.refreshing = false; w.evidence = false; w.feedback = None; w.settings = false; read(s, mode);
}
fn apply(s: &mut State) {
    let w = &s.plugins.calendar_view;
    let r = Request { from: w.from.text.clone(), to: w.to.text.clone(), timezone: w.zone.text.clone(), projects: w.projects.text.lines().filter(|s| !s.is_empty()).map(str::to_owned).collect() };
    if let Err(e)=r.validate() {s.plugins.calendar_view.validation=Some((false,e));return;} browse(s, r);
}
fn shift(s: &mut State, days: i64) {
    let w = &s.plugins.calendar_view;
    let Some(mut r) = w.report.as_ref().map(|r| r.request.clone()).or(w.request.clone()) else { return; };
    if let (Ok(from), Ok(to)) = (date(&r.from), date(&r.to)) { r.from = (from + Duration::days(days)).to_string(); r.to = (to + Duration::days(days)).to_string(); browse(s, r); }
}
fn saved(s: &mut State) {
    if s.plugins.calendar_collection.dispatching { return; }
    let input = s.plugins.calendar_view.saved_input.text.trim();
    let id = url::Url::parse(input).ok().and_then(|url| url.query_pairs().find(|(k,_)| k == "calendar-report").map(|(_,v)| v.into_owned())).unwrap_or_else(|| input.to_owned());
    if uuid::Uuid::parse_str(&id).is_err() { s.plugins.calendar_view.validation = Some((true,"Enter the saved report UUID, or copy it from a calendar-report link. No saved-report listing API is published.".into())); return; }
    let w = &mut s.plugins.calendar_view; if w.busy { return; } w.saved = Some(id); w.report = None; w.raw = None; w.selected = None; w.filter = None; w.evidence = false; w.settings = false; w.refreshing = false; read(s, ReadMode::Status);
}
fn confirmed(snapshot: client::Snapshot, session: &Session, now: u64) -> Result<client::Session, String> {
    if snapshot.health.as_deref() != Some("connected") || snapshot.last_success_at.is_none_or(|t| now.saturating_sub(t) >= 75_000) { return Err("Fresh connected inventory is required".into()); }
    let mut projects = HashSet::new();
    if snapshot.projects.iter().filter(|p| crate::identity::valid_id(&p.id)).any(|p| !projects.insert(&p.id)) { return Err("Registered project identity is ambiguous".into()); }
    let thread = session.thread.as_deref().filter(|id| crate::identity::valid_id(id)).ok_or("No valid recorded thread")?;
    let mut found = snapshot.projects.iter().filter(|p| crate::identity::valid_id(&p.id)).flat_map(|p| &p.sessions).filter(|s| s.id == session.id && s.thread_id.as_deref() == Some(thread) && (session.guild.is_empty() || s.guild_id.as_deref() == Some(&session.guild)));
    let s = found.next().cloned().ok_or("Recorded session/thread is not confirmed in fresh registered inventory. No conversation was synthesized.")?;
    if found.next().is_some() { return Err("Recorded session is ambiguous in inventory".into()); } Ok(s)
}
fn open_session(s: &mut State) {
    if s.demo || s.plugins.calendar_view.linking { return; } let w = &mut s.plugins.calendar_view;
    let Some(session) = w.report.as_ref().and_then(|r| w.selected.and_then(|i| r.data.blocks.get(i)).and_then(|b| r.data.sessions.iter().find(|session| session.id == b.session))).cloned() else { return; };
    let report_id = w.report.as_ref().unwrap().id.clone(); let selected = w.selected.unwrap();
    w.linking = true; w.link.request((s.port, session, report_id, selected), |(port, session, report_id, selected)| {
        let result = (|| { let snapshot = serde_json::from_value(client::get(port, "/api/snapshot")?).map_err(|e| e.to_string())?;
            confirmed(snapshot, &session, Utc::now().timestamp_millis().max(0) as u64) })();
        (report_id, selected, result)
    });
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = crate::calendar_collection::poll(s, now);
    changed |= document::poll_preview(s, now, tx);
    let visible = s.plugins.visible && s.plugins.calendar_view.visible && allowed(s);
    let w = &mut s.plugins.calendar_view;
    if !visible { w.read_mode = ReadMode::Status; }
    if let Some(result) = w.worker.take() {
        changed = true; w.busy = false; w.next_poll = now + 1.2;
        if !result.as_ref().is_ok_and(|v| w.read_mode.needs_refresh(&v.status, Utc::now())) {
            w.read_mode = ReadMode::Status;
        }
        match result { Ok(out) => accept_collection(w,out,now), Err(e) => { w.error = Some(e); w.refreshing = false; } }
    }
    // Keep the intent only until the cross-window guard finishes loading.
    let mode = w.read_mode;
    if !w.busy && mode != ReadMode::Status && crate::calendar_collection::start(s, mode == ReadMode::Force) {
        s.plugins.calendar_view.read_mode = ReadMode::Status;
        changed = true;
    }
    let w = &mut s.plugins.calendar_view;
    if let Some((id, selected, result)) = w.link.take() { changed = true; w.linking = false;
        // Results from a workspace left while loading must not steal navigation.
        if s.plugins.visible && s.plugins.calendar_view.visible && s.plugins.calendar_view.report.as_ref().is_some_and(|r| r.id == id) && s.plugins.calendar_view.selected == Some(selected) {
            match result { Ok(session) => crate::open_thread(s, session, tx), Err(e) => s.plugins.calendar_view.error = Some(e) }
        }
    }
    let w = &s.plugins.calendar_view;
    if visible && !w.busy && w.refreshing && w.saved.is_none() && now >= w.next_poll { read(s, ReadMode::Status); }
    let w = &mut s.plugins.calendar_view;
    if s.plugins.visible && w.visible && w.timeline_restore && w.report.is_some() {
        let xy=w.scrolls.get(&serde_json::to_string(&w.report.as_ref().unwrap().request).unwrap()).map(|v|v.get()).unwrap_or([0.0,364.0]);
        tx.scroll_to_instant("calendar-days",xy[0],0.0);tx.scroll_to_instant("calendar-timeline",0.0,xy[1]);w.timeline_restore=false;
    }
    changed
}
pub(crate) fn accept_collection(w: &mut Workspace, out: Loaded, now: f64) {
    if w.report.as_ref().map(|r|&r.id)!=out.status.report.as_ref().map(|r|&r.id) { w.preview = None; }
    w.next_poll=now+1.2; w.refreshing=out.status.refreshing; w.error=out.status.error;
    if w.saved.is_some() { if let Some(r)=&out.status.report {w.form(&r.request);} }
    if w.report.as_ref().map(|r|&r.id)!=out.status.report.as_ref().map(|r|&r.id) {w.selected=None;w.repository_selected=None;w.filter=None;w.feedback=None;w.timeline_restore=true;w.fits.clear();w.source_details=false;}
    if let Some(r)=&out.status.report {
        let key=serde_json::to_string(&r.request).unwrap();
        if w.scrolls.len()>=32 && !w.scrolls.contains_key(&key) {w.scrolls.pop_first();}
        w.scrolls.entry(key).or_insert_with(||std::rc::Rc::new(std::cell::Cell::new([0.0,364.0])));
    }
    w.report=out.status.report;w.raw=Some(out.raw);
}
fn copy(s: &State, value: impl Into<String>) -> El { crate::proposals::copy(s, value) }
fn field(s: &State, edit: &TextEdit, key: &str, label: &str, get: fn(&mut State) -> &mut TextEdit) -> El {
    let t = s.preferences.theme();let invalid=s.plugins.calendar_view.validation.as_ref().is_some_and(|(saved,_)|*saved==(key=="calendar-saved-id"));
    let input=text_input(edit, presentation::font(12.0)).key(key).label(label).invalid(invalid).described_by(if invalid {"calendar-settings-error"} else {"calendar-range-help"}).required(matches!(key,"calendar-from"|"calendar-to"|"calendar-zone")).w_full().padding(8.0).radius(6.0).border(1.0,t.rule).fill(t.surface).color(t.text).focus_ring(2.0, 2.0, t.ink).on_edit(get);
    let input=if key=="calendar-projects" {input.h(64.0)} else {input.single_line().h(34.0)};
    let input = match key {
        "calendar-from" | "calendar-to" => dates::field(s, input, key=="calendar-from"),
        _ => input,
    };
    col().w_full().gap(5.0).child(presentation::label(s,label,11.0)).child(input)
}
fn clock(value: i64, zone: &str) -> String {
    chrono::DateTime::from_timestamp_millis(value).and_then(|d| zone.parse::<chrono_tz::Tz>().ok().map(|z| d.with_timezone(&z).format("%Y-%m-%d %H:%M %Z %:z").to_string())).unwrap_or_else(|| format!("Invalid timestamp: {value}"))
}
fn usage(u: Option<&Usage>) -> String {
    let Some(u) = u.filter(|u| u.recorded > 0.0) else { return "Recorded usage unavailable (not zero)".into(); };
    let number=|value:Option<f64>|value.map(|v|v.to_string()).unwrap_or_else(||"Unavailable".into());
    format!("{} recorded tokens · {} calls without usage\nInput {} · Output {} · Reasoning {}\nCache read {} · Cache write {} · Delegated {}\nReasoning is separate; missing sources excluded.",u.total,u.missing,number(u.input),number(u.output),number(u.reasoning),number(u.cache.as_ref().map(|c|c.read)),number(u.cache.as_ref().map(|c|c.write)),number(u.delegated))
}
fn commits(s: &State, values: &[Commit]) -> El {
    let mut out = col().w_full().gap(6.0); for c in values { out = out.child(copy(s, format!("{} · {}\n{}\n{}", c.subject, c.hash, c.files.join("\n"), c.stats.as_ref().map(|d| format!("+{} −{} · {} binary", d.added,d.deleted,d.binary)).unwrap_or_else(|| "Diff statistics unavailable".into())))); } out
}
pub fn view(s: &State) -> El {
    document::view(s, false)
}
pub fn view_with_motion(s: &State, reduced: bool) -> El { document::view(s, reduced) }
pub fn overlays(s: &State) -> El { document::overlays(s) }
pub fn dismiss_preview(s:&mut State)->bool {s.plugins.calendar_view.preview.take().is_some()}
pub fn sidebar(s: &State) -> El {
    let t=s.preferences.theme();let mut out=col().key("calendar-sidebar").w(430.0).h_full().px(22.0).py(1.0).fill(t.surface).radius(14.0).border(1.0,t.rule);
    if allowed(s) {if let Some(r)=&s.plugins.calendar_view.report {out=out.child(presentation::summary(s,r));}else{out=out.child(copy(s,"Activity report · The summary will appear when a report is available."));}}else{out=out.child(copy(s,"Calendar is disabled or unavailable. Inspect Plugins for its setup reason."));}out
}

#[cfg(test)] mod tests {
    use super::*;
    fn request() -> Request { Request { from:"2026-12-06".into(),to:"2026-12-06".into(),timezone:"America/New_York".into(),projects:vec![] } }
    fn fixture() -> Value { json!({"report":{"id":"11111111-1111-4111-8111-111111111111","generatedAt":1796605200000i64,"request":request(),"data":{
        "week":"2026-12-06","timezone":"America/New_York","hours":1,"daily":[1],"dates":[1796533200000i64],
        "projects":[{"name":"Café","directory":"/fixture","color":"#ffffff","hours":1,"sessions":1}],
        "sessions":[{"id":"ses_fixture","title":"Retained work café","directory":"/fixture","project":"Café","guild":"100000000000000001","thread":"1580548865910898688","models":["fixture/model"],"prompt":"First recorded request","outcome":"Retained outcome, not a completion audit","status":"Final response","color":"#ffffff","estimatedHours":1,"commits":[],"possible":[]}],
        "blocks":[{"session":"ses_fixture","day":0,"start":1796562000000i64,"end":1796565600000i64,"minute":480,"duration":60,"lane":0,"lanes":1}],
        "notes":["Coverage incomplete"],"method":"Retained evidence only","summary":{"lines":["Synthetic activity summary"],"followups":[]},
        "repositoryActivity":[{"directory":"/fixture","days":[{"available":false,"commits":0}]}],"inventory":[{"project":"Café","sessions":1}]
    }},"refreshing":false,"error":null}) }
    #[test] fn browsing_uses_reporting_day_for_cache_expiry_and_never_retries_polls() {
        let mut status = decode(fixture(), &request(), None).unwrap().status;
        // Still Dec 6 in New York, already Dec 7 in UTC.
        let now = "2026-12-07T04:59:59Z".parse::<chrono::DateTime<Utc>>().unwrap();
        status.report.as_mut().unwrap().generated_at = now.timestamp_millis() - 120_000;
        assert!(!ReadMode::Browse.needs_refresh(&status, now));
        assert!(ReadMode::Force.needs_refresh(&status, now));
        status.report.as_mut().unwrap().generated_at -= 1;
        assert!(ReadMode::Browse.needs_refresh(&status, now));
        let midnight = now + Duration::seconds(1);
        assert!(!ReadMode::Browse.needs_refresh(&status, midnight));
        status.report.as_mut().unwrap().generated_at = midnight.timestamp_millis() - 86_400_001;
        assert!(ReadMode::Browse.needs_refresh(&status, midnight));
        assert!(!ReadMode::Status.needs_refresh(&status, midnight));
        status.report = None;
        assert!(ReadMode::Browse.needs_refresh(&status, now));
        assert!(!ReadMode::Status.needs_refresh(&status, now));
        status.error = Some("Collection failed".into());
        assert!(!ReadMode::Browse.needs_refresh(&status, now));
        assert!(ReadMode::Force.needs_refresh(&status, now));
        status.error = None;
        status.refreshing = true;
        assert!(!ReadMode::Browse.needs_refresh(&status, now));
        assert!(!ReadMode::Force.needs_refresh(&status, now));
    }
    #[test] fn request_dates_ranges_and_timezones_are_exact() {
        assert!(request().validate().is_ok());
        for (from,to,zone) in [("2026-02-30","2026-03-01","UTC"),("2026-12-6","2026-12-06","UTC"),("2026-12-06","2026-12-13","UTC"),("2026-12-06","2026-12-05","UTC"),("2026-12-06","2026-12-06","Mars/Unknown")] {
            let r = Request {from:from.into(),to:to.into(),timezone:zone.into(),projects:vec![]}; assert!(r.validate().is_err());
        }
        let r = Request::week("Pacific/Auckland").unwrap(); assert_eq!(date(&r.from).unwrap().weekday().num_days_from_sunday(),0); assert_eq!((date(&r.to).unwrap()-date(&r.from).unwrap()).num_days(),6);
    }
    #[test] fn cached_and_saved_report_identity_and_evidence_are_checked() {
        let raw = fixture(); let out = decode(raw.clone(),&request(),None).unwrap(); assert_eq!(out.status.report.unwrap().data.sessions[0].prompt,"First recorded request"); assert!(out.raw["report"]["data"]["repositoryActivity"].is_array());
        let mut other = request(); other.timezone = "UTC".into(); assert!(decode(raw.clone(),&other,None).is_err());
        assert!(decode(raw.clone(),&other,Some("11111111-1111-4111-8111-111111111111")).is_ok());
        assert!(decode(raw.clone(),&other,Some("22222222-2222-4222-8222-222222222222")).is_err());
        for (path,value) in [("/report/data/timezone",json!("UTC")),("/report/data/dates",json!([])),("/report/data/dates/0",json!(0)),("/report/data/blocks/0/session",json!("other")),("/report/data/blocks/0/day",json!(1)),("/report/data/blocks/0/lanes",json!(0)),("/report/data/blocks/0/duration",json!(-1)),("/report/id",json!("invalid"))] {
            let mut bad = raw.clone(); *bad.pointer_mut(path).unwrap()=value; assert!(decode(bad,&request(),None).is_err(),"{path}");
        }
        let mut bad=raw.clone(); let session=bad["report"]["data"]["sessions"][0].clone(); bad["report"]["data"]["sessions"].as_array_mut().unwrap().push(session); assert!(decode(bad,&request(),None).is_err());
        assert!(decode(json!({"report":null,"refreshing":false,"error":null}),&request(),None).is_ok());
        assert!(decode(json!({"refreshing":false}),&request(),None).is_err());
    }
    #[test] fn exact_session_navigation_requires_fresh_unique_registered_inventory() {
        let session = decode(fixture(),&request(),None).unwrap().status.report.unwrap().data.sessions.remove(0);
        let snapshot = json!({"health":"connected","lastSuccessAt":1000,"projects":[{"id":"100000000000000100","name":"Fixture","sessions":[{"id":"ses_fixture","title":"Current title","threadId":session.thread,"guildId":session.guild,"status":"idle"}]}]});
        let run = |v| confirmed(serde_json::from_value(v).unwrap(),&session,1000);
        assert_eq!(run(snapshot.clone()).unwrap().title,"Current title");
        for (path,value) in [("/health",json!("stale")),("/lastSuccessAt",Value::Null),("/projects/0/sessions/0/id",json!("other")),("/projects/0/sessions/0/guildId",json!("100000000000000002")),("/projects/0/id",json!("invalid"))] { let mut bad=snapshot.clone(); *bad.pointer_mut(path).unwrap()=value; assert!(run(bad).is_err()); }
        let mut bad=snapshot.clone(); let p=bad["projects"][0].clone(); bad["projects"].as_array_mut().unwrap().push(p); assert!(run(bad).is_err());
    }
    #[test] fn dark_light_native_calendar_preserves_full_evidence_without_work_dispatch() {
        for light in [false,true] {
            let mut s=crate::initial(); s.demo=true; s.plugins.visible=true;
            s.plugins.data=Some(crate::plugins::decode(json!({"plugins":[{"id":"calendar","enabled":true,"available":true,"reason":null,"timezone":"America/New_York"}]})).unwrap());
            let out=decode(fixture(),&request(),None).unwrap(); let w=&mut s.plugins.calendar_view;
            w.visible=true; w.form(&request()); w.request=Some(request()); w.report=out.status.report; w.raw=Some(out.raw); w.selected=Some(0); w.source_details=true;
            if light { s.preferences.mode=crate::appearance::Mode::Light; }
            let mut rt=rune::Runtime::new(s,|s,_| rune::el().w_full().h_full().child(view(s)).child(overlays(s)),(1080.0,800.0),rune::Env::new(!light,1.0));
            for _ in 0..3 {rt.frame(0.016);}
            for key in ["calendar-workspace","calendar-toolbar","calendar-status","calendar-timeline","calendar-day-0","calendar-block-0","calendar-detail","calendar-detail-close","calendar-detail-evidence","calendar-detail-source","calendar-original-discord"] { assert!(rt.find(key).is_some(),"{key}"); }
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test] fn timeline_scroll_is_range_scoped_and_same_report_status_preserves_selection() {
        let mut w=Workspace::new();accept_collection(&mut w,decode(fixture(),&request(),None).unwrap(),1.0);
        let key=serde_json::to_string(&request()).unwrap();w.scrolls[&key].set([72.0,800.0]);w.selected=Some(0);w.filter=Some("/fixture".into());w.timeline_restore=false;
        accept_collection(&mut w,decode(fixture(),&request(),None).unwrap(),2.0);
        assert_eq!(w.scrolls[&key].get(),[72.0,800.0]);assert_eq!(w.selected,Some(0));assert!(!w.timeline_restore);
        let mut next=fixture();next["report"]["id"]=json!(uuid::Uuid::new_v4().to_string());accept_collection(&mut w,decode(next,&request(),None).unwrap(),3.0);
        assert_eq!(w.scrolls[&key].get(),[72.0,800.0]);assert!(w.timeline_restore);assert!(w.selected.is_none());
    }
    #[test] fn dst_repeated_clock_hours_keep_exact_offsets_and_invalid_summary_counts_reject() {
        let mut raw=fixture();let stamp=|v:&str|chrono::DateTime::parse_from_rfc3339(v).unwrap().timestamp_millis();
        raw["report"]["request"]["from"]=json!("2026-11-01");raw["report"]["request"]["to"]=json!("2026-11-01");raw["report"]["data"]["week"]=json!("2026-11-01");
        raw["report"]["data"]["dates"][0]=json!(stamp("2026-11-01T00:00:00-04:00"));
        raw["report"]["data"]["blocks"][0]["start"]=json!(stamp("2026-11-01T01:30:00-04:00"));
        raw["report"]["data"]["blocks"][0]["end"]=json!(stamp("2026-11-01T01:30:00-05:00"));raw["report"]["data"]["blocks"][0]["minute"]=json!(90);
        let r:Request=serde_json::from_value(raw["report"]["request"].clone()).unwrap();let out=decode(raw.clone(),&r,None).unwrap();let report=out.status.report.unwrap();
        assert!(clock(report.data.blocks[0].start,&r.timezone).contains("-04:00"));assert!(clock(report.data.blocks[0].end,&r.timezone).contains("-05:00"));
        for (path,value) in [("/report/data/blocks/0/start",json!(stamp("2026-10-31T01:30:00-04:00"))),("/report/data/blocks/0/lane",json!(0.5)),("/report/data/repositoryActivity/0/days/0/commits",json!(-1)),("/report/data/inventory/0/sessions",json!(-1))] {let mut bad=raw.clone();*bad.pointer_mut(path).unwrap()=value;assert!(decode(bad,&r,None).is_err(),"{path}");}
    }
    #[test] fn structured_summary_preserves_unavailable_evidence_without_hidden_sidebar_duplication() {
        for hidden in [false,true] {
            let mut s=crate::initial();s.demo=true;s.plugins.visible=true;s.preferences.sidebar_hidden=hidden;
            s.plugins.data=Some(crate::plugins::decode(json!({"plugins":[{"id":"calendar","enabled":true,"available":true,"reason":null,"timezone":"America/New_York"}]})).unwrap());
            s.plugins.calendar_view.visible=true;accept_collection(&mut s.plugins.calendar_view,decode(fixture(),&request(),None).unwrap(),0.0);s.plugins.calendar_view.coverage_details=true;
            s.plugins.calendar_view.ribbons[5]=true;
            let mut rt=rune::Runtime::new(s,|s,_|if s.preferences.sidebar_hidden{view(s)}else{sidebar(s)},(1080.0,800.0),rune::Env::new(true,1.0));
            for _ in 0..3{rt.frame(0.016);}
            if hidden {assert!(rt.find("calendar-timeline").is_some());assert!(rt.find("calendar-summary").is_none());}
            else {for key in ["calendar-summary","calendar-repository-table","calendar-repository-0-0","calendar-summary-session-0","calendar-coverage"] {assert!(rt.find(key).is_some(),"{key}");}}
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test] fn calendar_toolbar_and_timeline_follow_source_geometry() {
        let mut s=crate::initial();s.demo=true;s.plugins.visible=true;
        s.plugins.data=Some(crate::plugins::decode(json!({"plugins":[{"id":"calendar","enabled":true,"available":true,"reason":null,"timezone":"America/New_York"}]})).unwrap());
        s.plugins.calendar_view.visible=true;s.plugins.calendar_view.request=Some(request());accept_collection(&mut s.plugins.calendar_view,decode(fixture(),&request(),None).unwrap(),0.0);
        let mut rt=rune::Runtime::new(s,|s,_|view(s),(896.0,878.0),rune::Env::new(true,1.0));for _ in 0..60{rt.frame(0.016);}
        assert_eq!(rt.presented("calendar-toolbar").unwrap().0[3],52.0);
        assert_eq!(rt.presented("calendar-day-heading-0").unwrap().0[3],54.0);
        assert_eq!(rt.presented("calendar-timeline").unwrap().0[3],770.0);
        assert_eq!(rt.presented("calendar-day-0").unwrap().0[2],846.0,"viewport {:?}, measured {}",rt.presented("calendar-days"),rt.state.plugins.calendar_view.timeline_width);
        assert_eq!(rt.presented("calendar-block-0").unwrap().0[3],52.0);
        assert!(rt.state.composer.outgoing.is_empty());assert!(!rt.state.plugins.calendar_collection.dispatching);
    }
    #[test] fn existing_report_stays_visible_while_collecting_instead_of_mounting_a_loader() {
        let mut s=crate::initial();s.demo=true;
        s.plugins.data=Some(crate::plugins::decode(json!({"plugins":[{"id":"calendar","enabled":true,"available":true,"reason":null,"timezone":"America/New_York"}]})).unwrap());
        accept_collection(&mut s.plugins.calendar_view,decode(fixture(),&request(),None).unwrap(),0.0);
        s.plugins.calendar_view.refreshing=true;s.plugins.calendar_view.busy=true;
        let mut rt=rune::Runtime::new(s,|s,_|view(s),(896.0,878.0),rune::Env::new(true,1.0));rt.frame(0.0);
        assert!(rt.find("calendar-timeline").is_some());assert!(rt.find("calendar-loom").is_none());
    }
    #[test] fn summary_heatmap_keeps_unavailable_distinct_from_zero_and_full_report_charts() {
        let mut s=crate::initial();s.demo=true;s.plugins.visible=true;
        s.plugins.data=Some(crate::plugins::decode(json!({"plugins":[{"id":"calendar","enabled":true,"available":true,"reason":null,"timezone":"America/New_York"}]})).unwrap());
        accept_collection(&mut s.plugins.calendar_view,decode(fixture(),&request(),None).unwrap(),0.0);
        let mut rt=rune::Runtime::new(s,|s,_|sidebar(s),(430.0,878.0),rune::Env::new(true,1.0));rt.frame(0.0);
        let pinned = rt.presented("calendar-total").unwrap().0;
        let elements=rt.elements();let cell=elements.iter().find(|e|e.key.as_deref()==Some("calendar-repository-0-0")).unwrap();
        assert_eq!(cell.fill,rt.state.preferences.theme().row);assert!(cell.label.as_deref().is_some_and(|label|label.contains("unavailable (not zero)")));
        assert!(elements.iter().any(|e|e.text.as_deref()==Some("—")));
        assert!(rt.find("calendar-activity-bar-0").is_some());assert!(rt.find("calendar-token-bar-0").is_none());
        rt.update(|s,_|s.plugins.calendar_view.ribbons=[false,false,true,true,true,false]);rt.frame(0.016);
        assert!(rt.find("calendar-activity-bar-0").is_none());assert!(rt.find("calendar-token-bar-0").is_some());
        assert_eq!(rt.presented("calendar-total").unwrap().0,pinned);
        assert!(!rt.state.plugins.calendar_collection.dispatching);
    }
}
