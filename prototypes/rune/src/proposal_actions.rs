//! Human decisions use strict backend payloads and a separate local one-shot key.
//! The backend has no decision operation lookup: a missing acknowledgement stays
//! uncertain across restart, even if a later inventory looks unchanged.
use crate::{State, client, operation_journal::{Journal, Record, request_id}, proposals::{self, Proposal}, session_controls::button};
use rune::{El, Latest, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text_input};
use serde_json::{Value, json};

pub struct Editor {
    original: Proposal, status: &'static str, reason: TextEdit,
    submitted: bool, operation_id: Option<String>, discard: bool, error: Option<String>,
}
impl Editor {
    fn request(&self, now: u64) -> Result<Value, String> {
        let reason = self.reason.text.trim();
        if reason.encode_utf16().count() > 2000 { return Err("Decision note must be at most 2000 UTF-16 code units".into()); }
        if !["inbox", "snoozed", "done", "dismissed"].contains(&self.status) || self.original.pending() { return Err("Resolve pending session delivery before deciding".into()); }
        let mut payload = json!({"action":"decide","id":self.original.id,"revision":self.original.revision,"status":self.status,"reason":reason});
        if self.status == "snoozed" { payload["snoozedUntil"] = now.checked_add(86_400_000).ok_or("Invalid snooze time")?.into(); }
        Ok(payload)
    }
}
pub struct Actions {
    journal: Journal, worker: Latest<Result<Option<Record>, String>>,
    pub record: Option<Record>, pub busy: bool, pub error: Option<String>,
    pub editor: Option<Editor>, dismiss_confirm: bool, next_check: f64, refresh_after: bool,
    pub launch_editor: Option<crate::proposal_launch::Editor>,
    show_payload: bool,
}
impl Actions {
    pub fn new(port: u16) -> Self { Self { journal: Journal::new("proposal-operations", port), worker: Latest::default(), record: None, busy: false, error: None, editor: None, dismiss_confirm: false, next_check: 0.0, refresh_after: false, launch_editor: None, show_payload: false } }
    pub fn locked(&self) -> bool { self.busy || self.record.is_some() || self.error.is_some() }
    pub fn journal(&self) -> Journal { self.journal.clone() }
}
fn wall() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }
pub fn writable(s: &State) -> bool {
    !s.demo && s.chat_header.connected() && !s.proposals.busy && !s.proposals.delivery.busy && !s.proposals.resolution.locked() && s.proposals.error.is_none()
        && s.proposals.data.is_some() && s.proposals.fresh.is_some_and(|at| at.elapsed().as_secs() < 30)
}
fn validate(record: &Record) -> Result<(), String> {
    request_id(&record.request)?;
    let p = &record.request["payload"];
    let fields = if p["action"] == "decide" {
        p["status"].as_str().is_some_and(|v| ["inbox", "snoozed", "done", "dismissed"].contains(&v))
            && p["reason"].as_str().is_some_and(|r| r.encode_utf16().count() <= 2000)
            && p.as_object().is_some_and(|o| o.keys().all(|k| ["action", "id", "revision", "status", "reason", "snoozedUntil"].contains(&k.as_str())))
            && (p["status"] != "snoozed" || p["snoozedUntil"].as_u64().is_some())
    } else if p["action"] == "launch" {
        p["requestId"].as_str() == Some(request_id(&record.request)?)
            && p["approach"].as_str().is_some_and(|v| ["plan", "investigate", "implement"].contains(&v))
            && p["prompt"].as_str().is_some_and(|v| !v.trim().is_empty() && v.encode_utf16().count() <= 40_000)
            && p.as_object().is_some_and(|o| o.keys().all(|k| ["action", "id", "revision", "requestId", "prompt", "approach"].contains(&k.as_str())))
    } else { false };
    if !fields || !p["id"].as_str().is_some_and(proposals::uuid) || !p["revision"].as_str().is_some_and(proposals::uuid)
        || !record.request["projectId"].as_str().is_some_and(crate::identity::valid_id) { return Err("Invalid proposal operation; retained payload remains locked".into()); }
    if let Some(r) = &record.receipt {
        if r["id"].as_str() != Some(request_id(&record.request)?) || !matches!(r["state"].as_str(), Some("succeeded" | "unknown")) || r["updatedAt"].as_u64().is_none() { return Err("Invalid decision acknowledgement; retained payload remains locked".into()); }
    }
    Ok(())
}
fn load(j: &Journal) -> Result<Option<Record>, String> { let record = j.load()?; if let Some(r) = &record { validate(r)?; } Ok(record) }
pub(crate) fn fresh_project(port: u16, project: &str) -> Result<(), String> {
    let snapshot: client::Snapshot = serde_json::from_value(client::get(port, "/api/snapshot")?).map_err(|e| e.to_string())?;
    if snapshot.health.as_deref() != Some("connected") || snapshot.last_success_at.is_none_or(|at| wall().saturating_sub(at) >= 75_000)
        || snapshot.projects.iter().filter(|p| p.id == project && crate::identity::valid_id(&p.id)).count() != 1 { return Err("Fresh connected registered-project inventory is required before changing proposals".into()); }
    Ok(())
}
fn acknowledge(record: &Record, inventory: proposals::Inventory) -> Result<Value, String> {
    acknowledge_inventory(record, inventory, true)
}
fn acknowledge_inventory(record: &Record, inventory: proposals::Inventory, new_revision: bool) -> Result<Value, String> {
    let payload = &record.request["payload"];
    let p = inventory.proposals.iter().find(|p| Some(p.id.as_str()) == payload["id"].as_str()).ok_or("Decision response omitted the proposal")?;
    if payload["action"] == "launch" {
        let l = p.launch.as_ref().ok_or("Launch is not recorded; delivery remains uncertain")?;
        if l.id != request_id(&record.request)? || l.proposal_id != p.id || Some(l.prompt.as_str()) != payload["prompt"].as_str()
            || Some(l.approach.as_str()) != payload["approach"].as_str() || Some(p.project_id.as_str()) != record.request["projectId"].as_str() || (new_revision && Some(p.revision.as_str()) == payload["revision"].as_str()) {
            return Err("Launch response does not match the exact reviewed UUID, proposal, project, prompt and approach".into());
        }
        let delivered = l.receipt.state == "submitted" && p.session.as_ref().is_some_and(|s| l.receipt.thread_id.as_ref() == Some(&s.thread_id) && l.receipt.session_id.as_ref() == Some(&s.id));
        // 'succeeded' is only a local delivery-envelope state. Preserve the real
        // bridge state separately: it never means the agent finished its work.
        return Ok(json!({"id":request_id(&record.request)?,"state":if delivered || l.resolved_at.is_some() { "succeeded" } else { "unknown" },"updatedAt":p.updated_at,
            "deliveryState":l.receipt.state,"resolvedAt":l.resolved_at,"threadId":l.receipt.thread_id,"sessionId":l.receipt.session_id,"error":l.receipt.error}));
    }
    if Some(p.revision.as_str()) == payload["revision"].as_str() || Some(p.status.as_str()) != payload["status"].as_str()
        || Some(p.decision_reason.as_str()) != payload["reason"].as_str()
        || p.snoozed_until != payload["snoozedUntil"].as_u64() { return Err("Decision response does not confirm the exact reviewed fields; outcome remains uncertain".into()); }
    Ok(json!({"id":request_id(&record.request)?,"state":"succeeded","updatedAt":p.updated_at}))
}
/// Explicit read-only observations can settle a retained launch, but never send
/// or claim a new launch. A missing/mismatched launch must remain uncertain.
pub fn observe_launch(journal: &Journal, expected: &Record, inventory: &proposals::Inventory) -> Result<(), String> {
    validate(expected)?; acknowledge_inventory(expected, inventory.clone(), false)?;
    if let Some(record) = load(journal)?.filter(|r| r.request["payload"]["action"] == "launch" && r.request["requestId"] == expected.request["requestId"]) {
        let receipt = acknowledge_inventory(&record, inventory.clone(), false)?;
        journal.receipt(request_id(&record.request)?, receipt)?;
    }
    Ok(())
}
pub fn begin(s: &mut State, status: &'static str, tx: &mut Tx) {
    if !writable(s) || s.proposals.actions.locked() || s.proposals.actions.editor.is_some() || s.proposals.actions.launch_editor.is_some() { return; }
    let Some(p) = s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| Some(&p.id) == s.proposals.selected.as_ref())).filter(|p| !p.pending() && s.projects.iter().any(|project| project.id == p.project_id)).cloned() else { return; };
    s.proposals.actions.editor = Some(Editor { reason: TextEdit::new(&p.decision_reason), original: p, status, submitted: false, operation_id: None, discard: false, error: None });
    tx.focus("proposal-edit-reason", true);
}
/// Seed the existing reviewed editor; never submit from the document itself.
pub(super) fn begin_with_note(s: &mut State, status: &'static str, tx: &mut Tx) {
    let note = s.proposals.note.text.clone();
    let had_editor = s.proposals.actions.editor.is_some();
    begin(s, status, tx);
    if !had_editor && !note.is_empty() && let Some(editor) = &mut s.proposals.actions.editor { editor.reason = TextEdit::new(note); }
}
fn save(s: &mut State) {
    if !writable(s) || s.proposals.actions.locked() { return; }
    let Some(e) = &s.proposals.actions.editor else { return; }; if e.submitted { return; }
    let request = e.request(wall()).and_then(|p| {
        if s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| p.id == e.original.id)).is_none_or(|p| p.revision != e.original.revision || p.pending()) { return Err("Proposal revision changed. Fields retained; close and reopen after reviewing fresh evidence. No silent rebase.".into()); }
        Ok((e.original.project_id.clone(), p))
    });
    let request = match request { Ok(r) => r, Err(error) => { s.proposals.actions.editor.as_mut().unwrap().error = Some(error); return; } };
    if let Some(id) = submit(s, request.0, request.1) {
        let e = s.proposals.actions.editor.as_mut().unwrap(); e.submitted = true; e.operation_id = Some(id);
    }
}
pub fn submit(s: &mut State, project: String, payload: Value) -> Option<String> {
    if !writable(s) || s.proposals.actions.locked() { return None; }
    let id = payload["requestId"].as_str().map(str::to_owned).unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let request = json!({"requestId":id,"projectId":project,"payload":payload});
    if let Err(error) = validate(&Record { request: request.clone(), receipt: None }) { s.proposals.actions.error = Some(error); return None; }
    s.proposals.actions.busy = true; s.proposals.actions.refresh_after = true;
    let j = s.proposals.actions.journal.clone();
    s.proposals.actions.worker.request((j, s.port, request), |(j, port, request)| {
        fresh_project(port, request["projectId"].as_str().ok_or("Missing project")?)?;
        let record = j.claim_with(request, &crate::proposal_resolution::journal(port), |other| {
            if other.is_some() { Err("A resolution result is retained; inspect it before changing proposals".into()) } else { Ok(()) }
        })?; // Only this claim authorizes one POST.
        let result = client::post(port, "/api/proposals", &record.request["payload"]).and_then(proposals::decode).and_then(|data| acknowledge(&record, data)).and_then(|r| j.receipt(request_id(&record.request)?, r));
        if let Err(e) = result {
            let error = format!("{e}. This action may have completed. Inspect refreshed proposals and Discord before releasing the guard; this request will never be repeated automatically.");
            j.receipt(request_id(&record.request)?, json!({"id":request_id(&record.request)?,"state":"unknown","updatedAt":wall(),"error":error}))?;
        }
        load(&j)
    });
    Some(id)
}
fn close(s: &mut State) {
    if s.proposals.actions.busy { return; }
    let a = &mut s.proposals.actions;
    if let Some(e) = &mut a.editor {
        let durable = e.submitted && e.operation_id.as_deref().is_some_and(|id| a.record.as_ref().is_some_and(|r| r.request["requestId"].as_str() == Some(id)));
        if e.discard || durable { a.editor = None; } else { e.discard = true; }
    }
}
pub fn can_close(s: &mut State, tx: &mut Tx) -> bool {
    if !crate::proposal_launch::can_close(s, tx) { return false; }
    let a = &mut s.proposals.actions; let Some(e) = &mut a.editor else { return true; };
    if e.submitted && e.operation_id.as_deref().is_some_and(|id| a.record.as_ref().is_some_and(|r| r.request["requestId"].as_str() == Some(id))) { return true; }
    s.proposals.visible = true; s.schedules.visible = false;
    s.plugins.visible = false;
    e.error = Some("Close/discard this editor explicitly before closing the window. Your fields are retained here.".into()); tx.focus("proposal-editor-close", true); false
}
fn dismiss(s: &mut State) {
    let a = &mut s.proposals.actions; if a.busy { return; }
    let Some(r) = &a.record else { return; };
    if !r.receipt.as_ref().is_some_and(|r| r["state"] == "succeeded") && !a.dismiss_confirm { a.dismiss_confirm = true; return; }
    match request_id(&r.request).and_then(|id| a.journal.dismiss(id)) {
        Ok(()) => { a.record = None; a.error = None; a.dismiss_confirm = false; }
        Err(e) => a.error = Some(e),
    }
}
pub fn poll(s: &mut State, now: f64) -> bool {
    if s.demo { return false; } let mut changed = false;
    if let Some(result) = s.proposals.actions.worker.take() {
        changed = true; let a = &mut s.proposals.actions; a.busy = false; a.next_check = now + 2.0;
        match result {
            Ok(record) => {
                let completed = record.as_ref().is_some_and(|r| r.receipt.as_ref().is_some_and(|r| r["state"] == "succeeded"));
                if completed && a.editor.as_ref().is_some_and(|e| record.as_ref().is_some_and(|r| r.request["requestId"].as_str() == e.operation_id.as_deref())) { a.editor = None; }
                if completed && a.launch_editor.as_ref().is_some_and(|e| record.as_ref().is_some_and(|r| r.request["requestId"].as_str() == e.operation_id.as_deref())) { a.launch_editor = None; }
                a.record = record; a.error = None;
            }
            Err(error) => { if let Ok(record) = a.journal.load() { a.record = record; } a.error = Some(error); }
        }
        if s.proposals.actions.refresh_after { s.proposals.actions.refresh_after = false; proposals::refresh(s); }
    }
    // Do not briefly disable focused confirmation controls for a local disk read.
    // The durable claim still detects another process while an editor is open.
    if now >= s.proposals.actions.next_check && !s.proposals.actions.busy && s.proposals.actions.editor.is_none() && s.proposals.actions.launch_editor.is_none() && !s.proposals.resolution.reviewing() {
        s.proposals.actions.busy = true; let j = s.proposals.actions.journal.clone();
        s.proposals.actions.worker.request(j, |j| load(&j));
    }
    changed
}
pub fn status(s: &State) -> El {
    let a = &s.proposals.actions; let mut body = col().w_full().gap(8.0);
    if let Some(e) = &a.error { body = body.child(proposals::copy(s, e).key("proposal-operation-error").role("alert")); }
    if let Some(r) = &a.record {
        let launch = r.request["payload"]["action"] == "launch";
        if let Some(error) = r.receipt.as_ref().and_then(|r| r["error"].as_str()) { body = body.child(proposals::copy(s, error).key("proposal-operation-error").role("alert")); }
        let message = if launch {
            if r.receipt.as_ref().is_some_and(|r| r["state"] == "succeeded") { "Launch delivery recorded or explicitly resolved. Delivery is not AI completion. Continue the linked session instead of starting duplicate work." } else { "Launch delivery remains guarded. Inspect proposals and Discord; refresh only reads stored evidence and does not query the bridge operation. Never automatically relaunch." }
        } else if r.receipt.as_ref().is_some_and(|r| r["state"] == "succeeded") { "Decision acknowledged. This is a human decision, not an agent-completion signal." } else { "Decision outcome uncertain. Refresh and inspect proposals before releasing this guard. No automatic retry; an unchanged inventory does not prove it was never sent." };
        body = body.child(proposals::copy(s, message).key("proposal-operation-status").role("status"))
            .child(button(s, "proposal-operation-payload", if a.show_payload { "Hide retained reviewed request" } else { "Inspect full retained reviewed request" }, |s, _| s.proposals.actions.show_payload = !s.proposals.actions.show_payload).expanded(a.show_payload).controls("proposal-retained-fields"))
            .child(button(s, "proposal-operation-dismiss", if a.dismiss_confirm { "I checked proposals and Discord; release local guard" } else { "Dismiss local operation result…" }, |s, _| dismiss(s)).disabled(a.busy));
        if a.show_payload { body = body.child(proposals::copy(s, serde_json::to_string_pretty(&r.request).unwrap_or_default()).key("proposal-retained-fields")); }
        if a.dismiss_confirm { body = body.child(proposals::copy(s, "Check refreshed inventory, Discord and other clients first. Releasing the local guard does not resolve the backend launch guard, undo a decision, cancel work or resend anything. The retained fields will be removed only by this confirmation.").role("alert"))
            .child(button(s, "proposal-operation-keep", "Keep guard and retained fields", |s, _| s.proposals.actions.dismiss_confirm = false)); }
    }
    body
}
pub fn modal(s: &State) -> El {
    let a = &s.proposals.actions; let Some(e) = &a.editor else { return el(); }; let t = s.preferences.theme();
    let disabled = a.busy || e.submitted;
    let mut body = col().w_full().gap(12.0).child(proposals::copy(s, format!("Review decision: {}\n{}", e.status, e.original.title)).font(TextStyle::new(18.0, 500.0)))
        .child(proposals::copy(s, if e.status == "snoozed" { "Snooze until 24 hours after confirmation. No session is started." } else if e.status == "done" { "Mark done explicitly as a human decision. This does not infer AI completion or stop a running session." } else { "Changes only the proposal decision. No session is started or cancelled." }))
        .child(proposals::copy(s, "Decision note (optional, at most 2000 UTF-16 code units)"))
        .child(text_input(&e.reason, TextStyle::new(12.0, 400.0)).key("proposal-edit-reason").label("Decision note (optional)").w_full().h(100.0).padding(8.0).fill(t.row).color(t.text).focus_ring(2.0, 2.0, t.ink).disabled(disabled).on_edit(|s: &mut State| &mut s.proposals.actions.editor.as_mut().unwrap().reason))
        .child(row().gap(8.0).child(button(s, "proposal-editor-close", if e.discard { "Confirm discard" } else { "Close decision editor" }, |s, _| close(s)).disabled(a.busy))
            .child(button(s, "proposal-editor-save", "Confirm decision", |s, _| save(s)).disabled(disabled || a.locked() || !writable(s))));
    if let Some(error) = e.error.as_ref().or(a.error.as_ref()) { body = body.child(proposals::copy(s, error).key("proposal-editor-error").role("alert").color(t.danger)); }
    if e.submitted { body = body.child(proposals::copy(s, "Submitted once. Close to inspect its retained result; this form cannot submit again.").role("status")); }
    if e.discard { body = body.child(proposals::copy(s, "Discard unsaved decision fields? Already dispatched actions are not cancelled.").role("alert"))
        .child(button(s, "proposal-editor-keep", "Keep editing", |s, _| s.proposals.actions.editor.as_mut().unwrap().discard = false)); }
    el().key("proposal-decision-dialog").role("dialog").label("Review proposal decision").absolute(0.0, 0.0).w_full().h_full().padding(24.0).center().fill(crate::appearance::hex("#000000").alpha(0.65)).focus_return("proposals-refresh").modal_tx(true, |s, _| close(s))
        .child(col().w_full().max_w(760.0).max_h(800.0).padding(24.0).radius(14.0).fill(t.surface).border(1.0, t.rule).scroll(ScrollSpec::default()).child(body))
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn strict_payload_keeps_revision_and_unicode_note_without_local_key() {
        let mut data = proposals::tests::fixture();
        let p = proposals::decode(data.take()).unwrap().proposals.remove(0);
        let mut e = Editor { original: p, status: "snoozed", reason: TextEdit::new(" café 🦀 "), submitted: false, operation_id: None, discard: false, error: None };
        let p = e.request(123).unwrap(); assert_eq!(p["snoozedUntil"], 86_400_123_u64); assert_eq!(p["reason"], "café 🦀"); assert!(p.get("requestId").is_none());
        let record = Record { request: json!({"requestId":uuid::Uuid::new_v4().to_string(),"projectId":e.original.project_id,"payload":p}), receipt: None }; assert!(validate(&record).is_ok());
        assert!(acknowledge(&record, proposals::decode(proposals::tests::fixture()).unwrap()).is_err());
        e.reason = TextEdit::new("🦀".repeat(1001)); assert!(e.request(123).is_err());
        e.status = "progress"; assert!(e.request(123).is_err());
    }
    #[test] fn acknowledgement_requires_exact_reviewed_decision_and_a_new_revision() {
        let p = proposals::decode(proposals::tests::fixture()).unwrap().proposals.remove(0);
        let e = Editor { original: p, status: "dismissed", reason: TextEdit::new("Reviewed note"), submitted: false, operation_id: None, discard: false, error: None };
        let r = Record { request: json!({"requestId":uuid::Uuid::new_v4().to_string(),"projectId":e.original.project_id,"payload":e.request(1).unwrap()}), receipt: None };
        let mut v = proposals::tests::fixture(); let p = &mut v["proposals"][0];
        p["revision"] = uuid::Uuid::new_v4().to_string().into(); p["status"] = "dismissed".into(); p["decisionReason"] = "Reviewed note".into();
        assert_eq!(acknowledge(&r, proposals::decode(v.clone()).unwrap()).unwrap()["state"], "succeeded");
        for (key, value) in [("revision", e.original.revision.as_str()), ("status", "done"), ("decisionReason", "Other note")] {
            let mut bad = v.clone(); bad["proposals"][0][key] = value.into(); assert!(acknowledge(&r, proposals::decode(bad).unwrap()).is_err());
        }
        let mut bad = r.clone(); bad.request["payload"]["requestId"] = uuid::Uuid::new_v4().to_string().into(); assert!(validate(&bad).is_err());
    }
    #[test] fn launch_acknowledgement_preserves_guarded_bridge_states_and_exact_reviewed_identity() {
        let mut v = proposals::tests::fixture(); let id = uuid::Uuid::new_v4().to_string();
        let r = Record { request: json!({"requestId":id,"projectId":"100000000000000100","payload":{"action":"launch","id":v["proposals"][0]["id"],"revision":v["proposals"][0]["revision"],"requestId":id,"approach":"plan","prompt":"Reviewed exact prompt"}}), receipt: None };
        assert!(validate(&r).is_ok());
        let p = &mut v["proposals"][0]; p["revision"] = uuid::Uuid::new_v4().to_string().into();
        p["launch"] = json!({"id":id,"proposalId":p["id"],"prompt":"Reviewed exact prompt","approach":"plan","receipt":{"id":id,"state":"failed","messageIds":[],"updatedAt":4,"error":"May have published a thread"},"createdAt":3,"resolvedAt":null});
        let receipt = acknowledge(&r, proposals::decode(v.clone()).unwrap()).unwrap(); assert_eq!(receipt["state"], "unknown"); assert_eq!(receipt["deliveryState"], "failed");
        let mut bad = v.clone(); bad["proposals"][0]["launch"]["prompt"] = "Different prompt".into(); assert!(acknowledge(&r, proposals::decode(bad).unwrap()).is_err());
        let mut bad = v.clone(); bad["proposals"][0]["launch"]["approach"] = "implement".into(); assert!(acknowledge(&r, proposals::decode(bad).unwrap()).is_err());
        v["proposals"][0]["launch"]["receipt"]["state"] = "submitted".into();
        assert_eq!(acknowledge(&r, proposals::decode(v.clone()).unwrap()).unwrap()["state"], "unknown");
        v["proposals"][0]["session"] = json!({"id":"ses_exact","threadId":"1580548865910898688"});
        v["proposals"][0]["launch"]["receipt"]["sessionId"] = "ses_exact".into(); v["proposals"][0]["launch"]["receipt"]["threadId"] = "1580548865910898688".into();
        assert_eq!(acknowledge(&r, proposals::decode(v).unwrap()).unwrap()["state"], "succeeded");
    }
    #[test] fn explicit_observation_can_keep_the_same_revision_but_cannot_infer_a_missing_launch() {
        let mut v = proposals::tests::fixture(); let id = uuid::Uuid::new_v4().to_string();
        let r = Record { request: json!({"requestId":id,"projectId":"100000000000000100","payload":{"action":"launch","id":v["proposals"][0]["id"],"revision":v["proposals"][0]["revision"],"requestId":id,"approach":"plan","prompt":"Reviewed"}}), receipt: None };
        assert!(acknowledge_inventory(&r, proposals::decode(v.clone()).unwrap(), false).is_err());
        let p = &mut v["proposals"][0]; p["launch"] = json!({"id":id,"proposalId":p["id"],"prompt":"Reviewed","approach":"plan","receipt":{"id":id,"state":"unknown","messageIds":[],"updatedAt":4},"createdAt":3,"resolvedAt":null});
        assert!(acknowledge(&r, proposals::decode(v.clone()).unwrap()).is_err());
        assert_eq!(acknowledge_inventory(&r, proposals::decode(v.clone()).unwrap(), false).unwrap()["state"], "unknown");
        v["proposals"][0]["launch"]["resolvedAt"] = 5.into();
        assert_eq!(acknowledge_inventory(&r, proposals::decode(v).unwrap(), false).unwrap()["state"], "succeeded");
    }
}
