//! Published schedule inventory. Opening/refreshing this surface is GET-only.
use crate::{State, client, session_controls::button};
use rune::{El, Latest, ScrollSpec, TextEdit, TextStyle, Tx, col, row, text, text_input};
use serde::Deserialize;
use std::time::Duration;

fn next_run(task: &Schedule) -> String {
    if task.status == "failed" { return format!("No future run planned · failed {} schedule\nLast backend occurrence: {}", if task.kind == "at" { "one-time" } else { "recurring" }, task.next_run_at); }
    let label = if task.status == "running" { "Occurrence being dispatched" } else { "Next planned run" };
    let Ok(instant) = chrono::DateTime::parse_from_rfc3339(&task.next_run_at) else { return format!("{label}: time unavailable\nBackend timestamp: {}", task.next_run_at); };
    let stored = match task.timezone.parse::<chrono_tz::Tz>() {
        Ok(zone) => format!("{} · {}", instant.with_timezone(&zone).format("%a, %b %-d %Y · %H:%M %Z (UTC%:z)"), task.timezone),
        Err(_) => format!("{} (invalid stored timezone: {})", instant.to_rfc3339(), task.timezone),
    };
    format!("{label}: {stored}\nYour local time: {}\nBackend timestamp: {}", instant.with_timezone(&chrono::Local).format("%a, %b %-d %Y · %H:%M %Z (UTC%:z)"), task.next_run_at)
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: u64, pub project_id: String, pub name: Option<String>, pub status: String,
    pub kind: String, pub expression: String, pub timezone: String, pub next_run_at: String,
    pub prompt: Option<String>, pub preview: String, pub thread_id: Option<String>,
    pub notify_only: bool, pub agent: Option<String>, pub model: Option<String>,
    pub pre_run: Option<String>, pub allow_concurrency: bool, pub last_error: Option<String>,
    pub revision: String, pub editable: bool,
}
impl Schedule {
    pub fn title(&self) -> String {
        if let Some(name) = self.name.as_ref().filter(|n| !n.trim().is_empty()) { return name.trim().into(); }
        let value = self.prompt.as_ref().unwrap_or(&self.preview).split_whitespace().collect::<Vec<_>>().join(" ");
        if value.is_empty() { "Untitled schedule".into() } else if value.chars().count() > 70 { format!("{}…", value.chars().take(67).collect::<String>()) } else { value }
    }
    fn valid(&self) -> bool {
        self.id > 0 && self.id <= 9_007_199_254_740_991 && crate::identity::valid_id(&self.project_id)
            && self.thread_id.as_ref().is_none_or(|id| crate::identity::valid_id(id))
            && ["planned", "running", "failed"].contains(&self.status.as_str())
            && ["cron", "at"].contains(&self.kind.as_str())
            && self.revision.len() == 64 && self.revision.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory { pub schedules: Vec<Schedule>, pub checked_at: u64, #[serde(default)] pub names_supported: bool }
fn decode(value: serde_json::Value) -> Result<Inventory, String> {
    let data: Inventory = serde_json::from_value(value).map_err(|e| format!("Invalid schedules response: {e}"))?;
    let mut ids = std::collections::HashSet::new();
    if !data.schedules.iter().all(|task| task.valid() && ids.insert(task.id)) { return Err("Invalid or duplicate schedule metadata; changes disabled".into()); }
    Ok(data)
}
pub struct Workspace {
    pub visible: bool, pub worker: Latest<Result<Inventory, String>>, pub data: Option<Inventory>,
    pub selected: Option<u64>, pub error: Option<String>, busy: bool, next_refresh: f64,
    pub ops: crate::schedule_operations::Operations, pub editor: Option<crate::schedule_editor::Editor>,
    pub confirmation: Option<(String, Schedule)>, fresh: Option<std::time::Instant>,
    query: TextEdit, filter: &'static str, collapsed: std::collections::HashSet<String>,
}
impl Workspace {
    pub fn new(port: u16) -> Self { Self { visible: false, worker: Latest::default(), data: None, selected: None, error: None, busy: false, next_refresh: 0.0, ops: crate::schedule_operations::Operations::new(port), editor: None, confirmation: None, fresh: None, query: TextEdit::new(""), filter: "all", collapsed: Default::default() } }
}
pub fn writable(s: &State) -> bool { !s.demo && s.controls.supports("schedules-v1") && s.controls.error.is_none() && s.chat_header.connected() && s.schedules.error.is_none() && !s.schedules.busy && s.schedules.data.is_some() && s.schedules.fresh.is_some_and(|at| at.elapsed().as_secs() < 30) }
pub fn refresh(s: &mut State) {
    if s.demo || s.schedules.busy || !s.controls.supports("schedules-v1") { return; }
    s.schedules.busy = true;
    s.schedules.worker.request(s.port, |port| client::get(port, "/api/schedules").and_then(decode));
}
pub fn open(s: &mut State, tx: &mut Tx) {
    s.proposals.visible = false;
    s.plugins.visible = false;
    crate::reading::leave(s, tx); s.schedules.visible = true;
    refresh(s); tx.focus("schedules-refresh", true);
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = crate::schedule_operations::poll(s, now, tx);
    if let Some(result) = s.schedules.worker.take() {
        s.schedules.busy = false; s.schedules.next_refresh = now + 15.0; changed = true;
        match result {
            Ok(data) => {
                if !data.schedules.iter().any(|t| Some(t.id) == s.schedules.selected) { s.schedules.selected = data.schedules.first().map(|t| t.id); }
                s.schedules.data = Some(data); s.schedules.error = None; s.schedules.fresh = Some(std::time::Instant::now());
            }
            Err(error) => s.schedules.error = Some(error),
        }
    }
    if s.schedules.visible && !s.demo {
        if !s.controls.supports("schedules-v1") { return changed; }
        if !s.schedules.busy && now >= s.schedules.next_refresh { refresh(s); }
        tx.wake_after(Duration::from_secs(1));
    }
    changed
}
fn copy(s: &State, value: impl Into<String>) -> El {
    text(value.into()).selectable(true).font(TextStyle::new(12.0, 400.0).lh(21.0)).color(s.preferences.theme().text).w_full().wrap()
}
fn shown(task: &Schedule, project: &str, query: &str, filter: &str) -> bool {
    (filter == "all" || task.kind == filter) && format!("{} {} {project}", task.title(), task.prompt.as_deref().unwrap_or(&task.preview)).to_lowercase().contains(query)
}
pub fn sidebar(s: &State) -> El {
    let t = s.preferences.theme(); let w = &s.schedules;
    let mut body = col().key("schedule-list").role("group").label("Schedules by project").w_full().grow(1.0).min_h(0.0).gap(10.0).scroll(ScrollSpec::default());
    if let Some(data) = &w.data {
        let query = w.query.text.trim().to_lowercase();
        let mut projects: Vec<(String, String)> = s.projects.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
        for task in &data.schedules { if !projects.iter().any(|(id, _)| id == &task.project_id) { projects.push((task.project_id.clone(), format!("Unregistered project {}", task.project_id))); } }
        let mut count = 0;
        for (id, name) in projects {
            let tasks: Vec<_> = data.schedules.iter().filter(|task| task.project_id == id && shown(task, &name, &query, w.filter)).collect();
            if tasks.is_empty() { continue; }
            count += tasks.len(); let collapsed = w.collapsed.contains(&id); let target = id.clone();
            let mut group = col().w_full().gap(4.0).child(button(s, &format!("schedule-group-{id}"), &format!("{} # {name} · {} schedules", if collapsed { "▸" } else { "▾" }, tasks.len()), move |s, _| { if !s.schedules.collapsed.remove(&target) { s.schedules.collapsed.insert(target.clone()); } }).checked(!collapsed));
            if !collapsed { for task in tasks { let id = task.id; group = group.child(button(s, &format!("schedule-{id}"), &format!("{} · #{id} · {}", task.title(), task.status), move |s, _| s.schedules.selected = Some(id)).checked(w.selected == Some(id))); } }
            body = body.child(group);
        }
        if count == 0 { body = body.child(copy(s, if w.query.text.is_empty() && w.filter == "all" { "No schedules yet. Use New schedule to add one." } else { "No matching schedules." }).role("status")); }
    } else { body = body.child(copy(s, if w.busy { "Loading schedules…" } else { "Schedules unavailable." }).role("status")); }
    let mut filters = row().w_full().gap(6.0).wrap();
    for (key, label) in [("all", "All"), ("cron", "Recurring"), ("at", "One-time")] { filters = filters.child(button(s, &format!("schedule-filter-{key}"), label, move |s, _| s.schedules.filter = key).checked(w.filter == key)); }
    col().key("schedules-sidebar").w(430.0).h_full().padding(16.0).gap(12.0).fill(t.surface).radius(14.0).border(1.0, t.rule)
        .child(copy(s, "Project schedules").font(TextStyle::new(16.0, 500.0)))
        .child(text_input(&w.query, TextStyle::new(12.0, 400.0)).key("schedule-search").label("Search projects or schedules").placeholder("Search projects or schedules…", t.subtle).single_line().w_full().h(36.0).padding(8.0).fill(t.row).color(t.text).radius(6.0).focus_ring(2.0, 2.0, t.ink).on_edit(|s: &mut State| &mut s.schedules.query))
        .child(filters).child(body)
}
pub fn view(s: &State) -> El {
    let t = s.preferences.theme(); let w = &s.schedules;
    let mut body = col().key("schedules-document").w_full().grow(1.0).min_h(0.0).padding(24.0).gap(16.0).scroll(ScrollSpec::default());
    body = body.child(operation_notice(s));
    if !s.controls.supports("schedules-v1") { body = body.child(copy(s, "Schedules require a connected bridge with schedules-v1 support. No requests or changes are made on unsupported bridges.").role("status")); }
    if let Some(error) = &w.error { body = body.child(copy(s, format!("Schedules unavailable: {error}. Displayed inventory may be stale; changes are disabled.")).key("schedules-error").role("alert").color(t.danger)); }
    if let Some(data) = &w.data {
        body = body.child(copy(s, format!("Last successful inventory: {} (backend Unix milliseconds) · schedule names {}", data.checked_at, if data.names_supported && s.controls.supports("schedule-names-v1") { "supported" } else { "unavailable" })).color(t.subtle));
        // Detached/hidden-sidebar windows still expose the same navigation surface.
        if s.detached || s.preferences.sidebar_hidden { body = body.child(sidebar(s).w_full().h(220.0)); }
        if data.schedules.is_empty() { body = body.child(copy(s, "No schedules yet.").key("schedules-empty").role("status")); }
        if let Some(task) = data.schedules.iter().find(|task| Some(task.id) == w.selected) {
            let project = s.projects.iter().find(|p| p.id == task.project_id).map_or(task.project_id.as_str(), |p| p.name.as_str());
            let disabled = !writable(s) || w.ops.locked();
            body = body.child(row().w_full().gap(8.0).wrap()
                .child(button(s, "schedule-run", "Run now…", |s, tx| confirm(s, "run", tx)).disabled(disabled || !task.editable))
                .child(button(s, "schedule-edit", "Edit schedule", crate::schedule_editor::edit).disabled(disabled || !task.editable || task.prompt.is_none()))
                .child(button(s, "schedule-delete", "Delete schedule…", |s, tx| confirm(s, "delete", tx)).disabled(disabled)));
            body = body.child(text(task.title()).key("schedule-title").font(TextStyle::new(18.0, 500.0)).color(t.text).w_full().wrap())
                .child(copy(s, format!("{} · {}", if task.status == "running" { "Dispatching (not AI completion)" } else { &task.status }, if task.kind == "at" { "One-time" } else { "Recurring" })))
                .child(copy(s, next_run(task)).key("schedule-next-run"))
                .child(copy(s, format!("Project: {project}\nDestination: {}\nExpression: {}\nTimezone: {}", task.thread_id.as_ref().map(|id| format!("Continue thread {id}")).unwrap_or_else(|| if task.notify_only { "Channel notification only".into() } else { "New conversation each run".into() }), task.expression, task.timezone)))
                .child(copy(s, "Instruction · full saved prompt").color(t.subtle))
                .child(copy(s, task.prompt.as_deref().unwrap_or("The stored payload could not be decoded. Its preview is not safe to edit.")).key("schedule-instruction"))
                .child(copy(s, format!("Agent: {}\nModel: {}\nOverlap: {}\nEditable: {}\nRevision: {}", task.agent.as_deref().unwrap_or("Default"), task.model.as_deref().unwrap_or("Project default"), if task.allow_concurrency { "Allow concurrent sessions" } else if task.kind == "at" { "Wait while previous session is busy" } else { "Skip while previous session is busy" }, task.editable, task.revision)));
            if let Some(command) = &task.pre_run { body = body.child(copy(s, format!("Pre-run shell command (read-only):\n{command}\nRuns on the Kimaki machine, including Run now. Saving never executes this command.")).key("schedule-prerun")); }
            if let Some(error) = &task.last_error { body = body.child(copy(s, format!("Dispatch error: {error}")).key("schedule-dispatch-error").role("alert").color(t.danger)); }
        }
    } else if w.busy { body = body.child(copy(s, "Loading schedules…").role("status")); }
    col().key("schedules-workspace").grow(1.0).min_w(0.0).h_full().fill(t.surface).radius(14.0).border(1.0, t.rule)
        .child(row().w_full().padding(16.0).gap(8.0).center_y()
            .child(text("Project schedules").font(TextStyle::new(16.0, 500.0)).color(t.text).grow(1.0))
            .child(button(s, "schedules-refresh", "Refresh schedules", |s, _| refresh(s)).disabled(w.busy || !s.controls.supports("schedules-v1")))
            .child(button(s, "schedule-new", "New schedule", crate::schedule_editor::create).disabled(!writable(s) || w.ops.locked()))
            .child(button(s, "schedules-close", "Return to conversation", |s, tx| { s.schedules.visible = false; crate::reading::restore(s, tx); })))
        .child(body)
}
fn confirm(s: &mut State, action: &str, tx: &mut Tx) {
    if !writable(s) || s.schedules.ops.locked() { return; }
    if let Some(task) = s.schedules.data.as_ref().and_then(|d| d.schedules.iter().find(|t| Some(t.id) == s.schedules.selected)).filter(|t| action == "delete" || t.editable).cloned() {
        s.schedules.confirmation = Some((action.into(), task)); tx.focus("schedule-confirm-cancel", true);
    }
}
fn operation_notice(s: &State) -> El {
    let ops = &s.schedules.ops; let t = s.preferences.theme(); let mut notice = col().key("schedule-operation").w_full().gap(8.0);
    if let Some(error) = &ops.error { notice = notice.child(copy(s, error.clone()).key("schedule-operation-error").role("alert").color(t.danger)); }
    if let Some(error) = &ops.link_error { notice = notice.child(copy(s, error.clone()).key("schedule-thread-error").role("alert").color(t.danger)); }
    let Some(record) = &ops.record else { return notice; };
    let id = record.request["requestId"].as_str().unwrap_or("Invalid UUID");
    let state = ops.receipt.as_ref().map_or("Outcome unknown", |r| r.state.as_str());
    notice = notice.child(copy(s, format!("Schedule operation: {state} · {id}\nThis operation is never automatically submitted again. Pending dispatch is not AI completion.")).key("schedule-operation-status").role("status"));
    if let Some(receipt) = &ops.receipt {
        notice = notice.child(copy(s, format!("Action: {} · backend updated at {}", receipt.action, receipt.updated_at)));
        if let Some(error) = &receipt.error { notice = notice.child(copy(s, error.clone()).role("alert").color(t.danger)); }
        if receipt.state == "failed" && ["create", "edit"].contains(&receipt.action.as_str()) { notice = notice.child(button(s, "schedule-restore-failed", "Restore rejected fields for explicit editing (no automatic retry)", crate::schedule_editor::restore_failed).disabled(ops.busy || s.schedules.editor.is_some())); }
        if let Some(result) = &receipt.result {
            if result.ran == Some(false) { notice = notice.child(copy(s, format!("Occurrence not dispatched: {}", result.reason.as_deref().unwrap_or("No reason supplied")))); }
            if receipt.action == "run" && receipt.state == "succeeded" && result.ran == Some(true) {
                notice = notice.child(copy(s, "Dispatched to Kimaki. This does not mean the AI turn has finished."));
                if result.session_id.is_none() { notice = notice.child(copy(s, "No AI session was reported (notification-only runs do not create a conversation).")); }
                else { notice = notice.child(button(s, "schedule-open-thread", "Verify receipt thread in fresh inventory and open", |s, _| crate::schedule_operations::open_thread(s)).disabled(ops.linking || result.thread_id.is_none())); }
            }
        }
    }
    // Durable payload stays inspectable across restart even for failure/uncertainty.
    if let Ok(payload) = serde_json::to_string_pretty(&record.request) { notice = notice.child(copy(s, format!("Retained submitted fields:\n{payload}")).key("schedule-operation-payload")); }
    if ops.dismiss_confirm { notice = notice.child(copy(s, "Only dismiss after inspecting schedules and Discord. This does not cancel anything; an unknown operation may still complete.").role("alert").color(t.danger))
        .child(button(s, "schedule-keep-operation", "Keep checking operation", |s, _| s.schedules.ops.dismiss_confirm = false)); }
    notice.child(row().gap(8.0).wrap()
        .child(button(s, "schedule-check-operation", "Check operation status", |s, _| crate::schedule_operations::check(s)).disabled(ops.busy))
        .child(button(s, "schedule-dismiss-operation", if ops.dismiss_confirm { "I inspected schedules/Discord; dismiss without cancelling" } else { "Dismiss operation result…" }, |s, _| crate::schedule_operations::dismiss(s)).disabled(ops.busy)))
}

#[cfg(test)] mod tests {
    use super::*;
    fn fixture() -> serde_json::Value { serde_json::json!({"schedules":[{"id":1,"projectId":"1580548865910898688","name":null,"status":"planned","kind":"cron","expression":"0 12 * * 1","timezone":"America/Bogota","nextRunAt":"2027-01-01T17:00:00Z","prompt":"Full instruction\nCafé","preview":"Short preview","threadId":null,"notifyOnly":false,"agent":null,"model":null,"preRun":"printf check","allowConcurrency":false,"lastError":"Synthetic error","revision":"a".repeat(64),"editable":true}],"checkedAt":123,"namesSupported":true}) }
    #[test] fn validates_inventory_without_losing_advanced_fields() {
        let data = decode(fixture()).unwrap(); let task = &data.schedules[0];
        assert_eq!(task.prompt.as_deref(), Some("Full instruction\nCafé")); assert_eq!(task.timezone, "America/Bogota"); assert!(data.names_supported);
        let mut bad = fixture(); bad["schedules"][0]["revision"] = "A".repeat(64).into(); assert!(decode(bad).is_err());
        let mut duplicate = fixture(); let task = duplicate["schedules"][0].clone(); duplicate["schedules"].as_array_mut().unwrap().push(task); assert!(decode(duplicate).is_err());
    }
    #[test] fn next_run_uses_stored_zone_dst_and_safe_invalid_time_fallbacks() {
        let mut task = decode(fixture()).unwrap().schedules.remove(0);
        let shown = next_run(&task);
        assert!(shown.contains("12:00 -05 (UTC-05:00)"), "{shown}");
        assert!(shown.contains("America/Bogota") && shown.contains("Your local time:") && shown.contains(&task.next_run_at));
        task.timezone = "America/New_York".into();
        assert!(next_run(&task).contains("12:00 EST (UTC-05:00)"));
        task.next_run_at = "2027-07-01T17:00:00Z".into();
        assert!(next_run(&task).contains("13:00 EDT (UTC-04:00)"));
        task.timezone = "Invalid/Zone".into(); assert!(next_run(&task).contains("invalid stored timezone: Invalid/Zone"));
        task.next_run_at = "malformed".into(); assert!(next_run(&task).contains("time unavailable"));
        task.status = "failed".into(); assert!(next_run(&task).starts_with("No future run planned"));
        task.status = "running".into(); assert!(next_run(&task).starts_with("Occurrence being dispatched"));
    }
    #[test] fn sidebar_filters_full_instructions_projects_and_schedule_kind_without_changing_selection() {
        let task = decode(fixture()).unwrap().schedules.remove(0);
        assert!(shown(&task, "Native project", "native", "cron"));
        assert!(shown(&task, "Native project", "café", "all"));
        assert!(!shown(&task, "Native project", "café", "at"));
        assert!(!shown(&task, "Native project", "absent", "all"));
    }
    #[test] fn renders_schedule_details_without_dispatching_work() {
        let mut s = crate::initial(); s.demo = true; s.schedules.visible = true; s.schedules.selected = Some(1); s.schedules.data = Some(decode(fixture()).unwrap());
        let mut rt = rune::Runtime::new(s, |s, _| row().w_full().h_full().child(sidebar(s)).child(view(s)), (1400.0, 1000.0), rune::Env::new(true, 1.0));
        for _ in 0..3 { rt.frame(0.016); }
        for key in ["schedule-1", "schedule-instruction", "schedule-prerun", "schedule-dispatch-error"] { assert!(rt.find(key).is_some(), "{key}"); }
        assert!(rt.state.composer.outgoing.is_empty());
    }
}
