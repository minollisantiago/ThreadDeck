//! Published schedule inventory. Opening/refreshing this surface is GET-only.
use crate::{State, client, session_controls::button};
use rune::{El, Latest, ScrollSpec, TextStyle, Tx, col, row, text};
use serde::Deserialize;
use std::time::Duration;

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
}
impl Default for Workspace {
    fn default() -> Self { Self { visible: false, worker: Latest::default(), data: None, selected: None, error: None, busy: false, next_refresh: 0.0 } }
}
pub fn refresh(s: &mut State) {
    if s.demo || s.schedules.busy || !s.controls.supports("schedules-v1") { return; }
    s.schedules.busy = true;
    s.schedules.worker.request(s.port, |port| client::get(port, "/api/schedules").and_then(decode));
}
pub fn open(s: &mut State, tx: &mut Tx) {
    crate::reading::leave(s, tx); s.schedules.visible = true;
    refresh(s); tx.focus("schedules-refresh", true);
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if let Some(result) = s.schedules.worker.take() {
        s.schedules.busy = false; s.schedules.next_refresh = now + 15.0; changed = true;
        match result {
            Ok(data) => {
                if !data.schedules.iter().any(|t| Some(t.id) == s.schedules.selected) { s.schedules.selected = data.schedules.first().map(|t| t.id); }
                s.schedules.data = Some(data); s.schedules.error = None;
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
    text(value.into()).font(TextStyle::new(12.0, 400.0).lh(21.0)).color(s.preferences.theme().text).w_full().wrap()
}
pub fn view(s: &State) -> El {
    let t = s.preferences.theme(); let w = &s.schedules;
    let mut body = col().key("schedules-document").w_full().grow(1.0).min_h(0.0).padding(24.0).gap(16.0).scroll(ScrollSpec::default());
    if !s.controls.supports("schedules-v1") { body = body.child(copy(s, "Schedules require a connected bridge with schedules-v1 support. No requests or changes are made on unsupported bridges.").role("status")); }
    if let Some(error) = &w.error { body = body.child(copy(s, format!("Schedules unavailable: {error}. Displayed inventory may be stale; changes are disabled.")).key("schedules-error").role("alert").color(t.danger)); }
    if let Some(data) = &w.data {
        body = body.child(copy(s, format!("Last successful inventory: {} (backend Unix milliseconds) · schedule names {}", data.checked_at, if data.names_supported && s.controls.supports("schedule-names-v1") { "supported" } else { "unavailable" })).color(t.subtle));
        let mut tasks = col().key("schedule-list").role("group").label("Published schedules").w_full().max_h(220.0).scroll(ScrollSpec::default()).gap(4.0);
        for task in &data.schedules {
            let id = task.id; let label = format!("{} · #{} · {}", task.title(), id, task.status);
            tasks = tasks.child(button(s, &format!("schedule-{id}"), &label, move |s, _| s.schedules.selected = Some(id)).checked(w.selected == Some(id)));
        }
        body = body.child(tasks);
        if data.schedules.is_empty() { body = body.child(copy(s, "No schedules yet.").key("schedules-empty").role("status")); }
        if let Some(task) = data.schedules.iter().find(|task| Some(task.id) == w.selected) {
            let project = s.projects.iter().find(|p| p.id == task.project_id).map_or(task.project_id.as_str(), |p| p.name.as_str());
            body = body.child(text(task.title()).key("schedule-title").font(TextStyle::new(18.0, 500.0)).color(t.text).w_full().wrap())
                .child(copy(s, format!("{} · {} · {} · next: {}", if task.status == "running" { "Dispatching (not AI completion)" } else { &task.status }, if task.kind == "at" { "One-time" } else { "Recurring" }, task.timezone, task.next_run_at)))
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
            .child(button(s, "schedules-close", "Return to conversation", |s, tx| { s.schedules.visible = false; crate::reading::restore(s, tx); })))
        .child(body)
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
    #[test] fn renders_schedule_details_without_mutation_controls() {
        let mut s = crate::initial(); s.demo = true; s.schedules.visible = true; s.schedules.selected = Some(1); s.schedules.data = Some(decode(fixture()).unwrap());
        let mut rt = rune::Runtime::new(s, |s, _| view(s), (1000.0, 1000.0), rune::Env::new(true, 1.0));
        for _ in 0..3 { rt.frame(0.016); }
        for key in ["schedule-1", "schedule-instruction", "schedule-prerun", "schedule-dispatch-error"] { assert!(rt.find(key).is_some(), "{key}"); }
        assert!(rt.state.composer.outgoing.is_empty());
    }
}
