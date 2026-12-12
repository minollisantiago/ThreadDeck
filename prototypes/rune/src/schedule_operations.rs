//! Schedule mutations and reconciliation, kept separate from rendering/forms.
use crate::{State, client, operation_journal::{Journal, Record, request_id}};
use rune::{Latest, Tx};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt { pub id: String, pub action: String, pub state: String, pub updated_at: u64, pub error: Option<String>, pub result: Option<Outcome> }
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome { pub routine_id: u64, pub project_id: Option<String>, pub ran: Option<bool>, pub reason: Option<String>, pub thread_id: Option<String>, pub session_id: Option<String> }
fn decode(record: &Record, value: Value) -> Result<Receipt, String> {
    let receipt: Receipt = serde_json::from_value(value).map_err(|e| format!("Invalid operation receipt: {e}"))?;
    if receipt.id != request_id(&record.request)? || record.request["action"].as_str() != Some(&receipt.action)
        || !["accepted", "running", "succeeded", "failed", "unknown"].contains(&receipt.state.as_str()) { return Err("Mismatched operation receipt; outcome remains uncertain".into()); }
    if let Some(result) = &receipt.result {
        if result.routine_id == 0 || result.routine_id > 9_007_199_254_740_991
            || record.request["id"].as_u64().is_some_and(|id| id != result.routine_id)
            || result.project_id.as_ref().is_some_and(|id| !crate::identity::valid_id(id) || record.request["projectId"].as_str().is_some_and(|expected| expected != id))
            || result.thread_id.as_ref().is_some_and(|id| !crate::identity::valid_id(id)) { return Err("Invalid operation result; outcome remains uncertain".into()); }
    }
    Ok(receipt)
}
pub struct Operations {
    pub journal: Journal, pub worker: Latest<Result<Option<Record>, String>>,
    pub link: Latest<Result<client::Session, String>>, pub record: Option<Record>,
    pub receipt: Option<Receipt>, pub error: Option<String>, pub busy: bool, pub linking: bool,
    pub dismiss_confirm: bool, pub link_error: Option<String>, next_check: f64,
}
impl Operations {
    pub fn new(port: u16) -> Self { Self { journal: Journal::new("schedule-operations", port), worker: Latest::default(), link: Latest::default(), record: None, receipt: None, error: None, busy: false, linking: false, dismiss_confirm: false, link_error: None, next_check: 0.0 } }
    pub fn locked(&self) -> bool { self.busy || self.record.is_some() || self.error.is_some() }
}
fn reconcile(journal: &Journal, port: u16, supported: bool) -> Result<Option<Record>, String> {
    let Some(record) = journal.load()? else { return Ok(None); };
    if !supported { return Ok(Some(record)); }
    if let Some(value) = &record.receipt { let receipt = decode(&record, value.clone())?; if ["succeeded", "failed"].contains(&receipt.state.as_str()) { return Ok(Some(record)); } }
    let id = request_id(&record.request)?;
    let value = client::get(port, &format!("/api/schedules/operations/{id}"))?;
    decode(&record, value.clone())?; journal.receipt(id, value)?; journal.load()
}
pub fn check(s: &mut State) {
    if s.demo || s.schedules.ops.busy { return; }
    s.schedules.ops.busy = true; let j = s.schedules.ops.journal.clone();
    s.schedules.ops.worker.request((j, s.port, s.controls.supports("schedules-v1")), |(j, port, supported)| reconcile(&j, port, supported));
}
pub fn submit(s: &mut State, mut request: Value) {
    if s.demo || s.schedules.ops.locked() || !super::schedules::writable(s) { return; }
    request["requestId"] = uuid::Uuid::new_v4().to_string().into();
    if let Some(editor) = &mut s.schedules.editor { editor.operation_id = request["requestId"].as_str().map(str::to_owned); }
    s.schedules.ops.busy = true; s.schedules.ops.error = None;
    let journal = s.schedules.ops.journal.clone();
    s.schedules.ops.worker.request((journal, s.port, request), |(journal, port, request)| {
        let record = journal.claim(request)?; // Only this successful claim grants one POST.
        let id = request_id(&record.request)?;
        let result = client::post(port, "/api/schedules", &record.request).and_then(|value| { decode(&record, value.clone())?; journal.receipt(id, value) });
        // Preserve the journal on every error, including rejected POST and bad receipts.
        if let Err(error) = result { return Err(format!("{error}. Delivery may have completed. Check operation status; never automatically repeat it.")); }
        journal.load()
    });
}
pub fn dismiss(s: &mut State) {
    if s.schedules.ops.busy { return; }
    let Some(record) = &s.schedules.ops.record else { return; }; let Ok(id) = request_id(&record.request) else { return; };
    let final_state = s.schedules.ops.receipt.as_ref().is_some_and(|r| ["succeeded", "failed"].contains(&r.state.as_str()));
    if !final_state && !s.schedules.ops.dismiss_confirm { s.schedules.ops.dismiss_confirm = true; return; }
    match s.schedules.ops.journal.dismiss(id) {
        Ok(()) => { s.schedules.ops.record = None; s.schedules.ops.receipt = None; s.schedules.ops.error = None; s.schedules.ops.dismiss_confirm = false; }
        Err(e) => s.schedules.ops.error = Some(e),
    }
}
pub fn open_thread(s: &mut State) {
    if s.demo || s.schedules.ops.linking || !s.controls.supports("schedules-v1") { return; }
    let Some(receipt) = s.schedules.ops.receipt.as_ref().filter(|r| r.action == "run" && r.state == "succeeded") else { return; };
    let Some(result) = receipt.result.as_ref().filter(|r| r.ran == Some(true)) else { return; };
    let (Some(thread), Some(session)) = (&result.thread_id, &result.session_id) else { return; }; let project = result.project_id.clone();
    s.schedules.ops.linking = true;
    s.schedules.ops.link_error = None;
    s.schedules.ops.link.request((s.port, thread.clone(), session.clone(), project), |(port, thread, session, project)| {
        let snapshot: client::Snapshot = serde_json::from_value(client::get(port, "/api/snapshot")?).map_err(|e| e.to_string())?;
        let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        if snapshot.health.as_deref() != Some("connected") || snapshot.last_success_at.is_none_or(|at| wall.saturating_sub(at) >= 75_000) { return Err("Fresh connected project inventory is required".into()); }
        let mut matches = snapshot.projects.into_iter().filter(|p| crate::identity::valid_id(&p.id) && project.as_ref().is_none_or(|id| id == &p.id)).flat_map(|p| p.sessions).filter(|s| s.thread_id.as_ref() == Some(&thread) && s.id == session);
        let found = matches.next().ok_or("Receipt conversation is not yet confirmed in fresh project inventory")?;
        if matches.next().is_some() { return Err("Receipt conversation is ambiguous in inventory".into()); } Ok(found)
    });
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if s.demo { return false; } let mut changed = false;
    if let Some(result) = s.schedules.ops.link.take() {
        s.schedules.ops.linking = false; changed = true;
        match result { Ok(session) => crate::open_thread(s, session, tx), Err(e) => s.schedules.ops.link_error = Some(e) }
    }
    if let Some(result) = s.schedules.ops.worker.take() {
        s.schedules.ops.busy = false; s.schedules.ops.next_check = now + 2.0; changed = true;
        match result {
            Ok(record) => {
                let receipt = record.as_ref().and_then(|r| r.receipt.as_ref().map(|v| decode(r, v.clone()))).transpose();
                match receipt {
                    Ok(receipt) => {
                        let completed = receipt.as_ref().is_some_and(|r| r.state == "succeeded");
                        if receipt.as_ref().is_some_and(|r| ["succeeded", "failed"].contains(&r.state.as_str())) && s.schedules.ops.receipt.as_ref().is_none_or(|old| !["succeeded", "failed"].contains(&old.state.as_str())) { super::schedules::refresh(s); crate::refresh(s); }
                        if completed && s.schedules.editor.as_ref().is_some_and(|e| e.operation_id.as_deref() == receipt.as_ref().map(|r| r.id.as_str())) { s.schedules.editor = None; }
                        s.schedules.ops.record = record; s.schedules.ops.receipt = receipt; s.schedules.ops.error = None;
                    }
                    Err(e) => s.schedules.ops.error = Some(e),
                }
            }
            Err(e) => {
                // Read even when GET/POST failed so the recovery key/payload is visible.
                match s.schedules.ops.journal.load() { Ok(record) => s.schedules.ops.record = record, Err(_) => {} }
                s.schedules.ops.error = Some(e); super::schedules::refresh(s);
            }
        }
    }
    if now >= s.schedules.ops.next_check && !s.schedules.ops.busy { check(s); }
    tx.wake_after(std::time::Duration::from_secs(1)); changed
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn rejects_other_operations_actions_and_routine_ids() {
        let id = uuid::Uuid::new_v4().to_string(); let record = Record { request: serde_json::json!({"requestId":id,"action":"run","id":4}), receipt: None };
        let good = serde_json::json!({"id":id,"action":"run","state":"succeeded","updatedAt":1,"result":{"routineId":4,"ran":false,"reason":"busy"}});
        assert!(decode(&record, good.clone()).is_ok());
        for (key, value) in [("id", uuid::Uuid::new_v4().to_string()), ("action", "delete".into()), ("state", "complete".into())] { let mut v = good.clone(); v[key] = value.into(); assert!(decode(&record, v).is_err()); }
        let mut bad = good; bad["result"]["routineId"] = 5.into(); assert!(decode(&record, bad).is_err());
    }
}
