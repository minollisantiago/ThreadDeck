//! Checked backend guard resolution is a separate durable followup, never a
//! replacement for the original launch record and never permission to resend.
use crate::{State, client, operation_journal::{Journal, Record, request_id}, proposal_actions, proposals::{self, Inventory, Proposal}, session_controls::button};
use rune::{El, Latest, col};
use serde_json::{Value, json};

pub struct Resolution {
    journal: Journal, worker: Latest<Result<Option<Record>, String>>,
    record: Option<Record>, pub busy: bool, ready: bool, error: Option<String>,
    review: Option<Record>, checked: bool, dismiss_checked: bool, next_check: f64,
}
impl Resolution {
    pub fn new(port: u16) -> Self { Self { journal: journal(port), worker: Latest::default(), record: None, busy: false, ready: false, error: None, review: None, checked: false, dismiss_checked: false, next_check: 0.0 } }
    pub fn locked(&self) -> bool { !self.ready || self.busy || self.record.is_some() || self.error.is_some() }
    pub fn reviewing(&self) -> bool { self.review.is_some() }
    pub fn visible(&self) -> bool { self.record.is_some() || self.review.is_some() || self.error.is_some() }
}
pub fn journal(port: u16) -> Journal { Journal::new("proposal-resolutions", port) }
fn wall() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }
pub fn eligible(p: &Proposal) -> bool { p.launch.as_ref().is_some_and(|l| l.resolved_at.is_none() && matches!(l.receipt.state.as_str(), "unknown" | "failed")) }
fn reviewed(p: &Proposal) -> Result<Record, String> {
    if !eligible(p) { return Err("Only an unresolved unknown or failed delivery can be resolved. Check delivery status first.".into()); }
    let l = p.launch.as_ref().unwrap();
    Ok(Record { request: json!({"requestId":uuid::Uuid::new_v4().to_string(),"projectId":p.project_id,
        "launch":{"requestId":l.id,"projectId":p.project_id,"payload":{"action":"launch","id":p.id,"revision":p.revision,"requestId":l.id,"prompt":l.prompt,"approach":l.approach}},
        "payload":{"action":"resolve","id":p.id,"requestId":l.id,"checked":true}}), receipt: None })
}
fn expected(r: &Record) -> Record { Record { request: r.request["launch"].clone(), receipt: None } }
fn validate(r: &Record) -> Result<(), String> {
    let local = request_id(&r.request)?; let launch = expected(r); let backend = request_id(&launch.request)?;
    let p = &r.request["payload"]; let l = &launch.request["payload"];
    if local == backend || p != &json!({"action":"resolve","id":l["id"],"requestId":backend,"checked":true})
        || !l["id"].as_str().is_some_and(proposals::uuid) || !l["revision"].as_str().is_some_and(proposals::uuid)
        || l["action"] != "launch" || l["requestId"] != backend || !l["prompt"].as_str().is_some_and(|p| !p.trim().is_empty() && p.encode_utf16().count() <= 40_000)
        || !matches!(l["approach"].as_str(), Some("plan" | "investigate" | "implement"))
        || r.request["projectId"] != launch.request["projectId"] || !r.request["projectId"].as_str().is_some_and(crate::identity::valid_id) {
        return Err("Invalid retained resolution context; mutation remains locked".into());
    }
    if let Some(receipt) = &r.receipt { if receipt["id"] != local || !matches!(receipt["state"].as_str(), Some("succeeded" | "unknown")) || receipt["updatedAt"].as_u64().is_none() { return Err("Invalid retained resolution receipt".into()); } }
    Ok(())
}
fn matching<'a>(r: &Record, data: &'a Inventory) -> Result<&'a Proposal, String> {
    validate(r)?; let e = expected(r); let l = &e.request["payload"];
    let p = data.proposals.iter().find(|p| Some(p.id.as_str()) == l["id"].as_str()).ok_or("Resolution inventory omitted the proposal")?;
    let launch = p.launch.as_ref().ok_or("Missing launch does not prove no dispatch")?;
    if Some(p.project_id.as_str()) != r.request["projectId"].as_str() || Some(launch.id.as_str()) != l["requestId"].as_str()
        || Some(launch.prompt.as_str()) != l["prompt"].as_str() || Some(launch.approach.as_str()) != l["approach"].as_str() {
        return Err("Resolution evidence does not match the exact reviewed launch, project, prompt and approach".into());
    }
    Ok(p)
}
fn acknowledge(r: &Record, data: &Inventory) -> Result<Value, String> {
    let p = matching(r, data)?;
    let at = p.launch.as_ref().and_then(|l| l.resolved_at).ok_or("Backend has not confirmed resolution; guard retained")?;
    Ok(json!({"id":request_id(&r.request)?,"state":"succeeded","updatedAt":p.updated_at,"resolvedAt":at}))
}
fn load(j: &Journal) -> Result<Option<Record>, String> { let r = j.load()?; if let Some(r) = &r { validate(r)?; } Ok(r) }
fn observe(j: &Journal, original: &Journal, r: &Record, data: &Inventory) -> Result<(), String> {
    let receipt = acknowledge(r, data)?;
    // Settle the original launch only after exact matching resolvedAt evidence.
    proposal_actions::observe_launch(original, &expected(r), data)?;
    j.receipt(request_id(&r.request)?, receipt)
}
pub fn begin(s: &mut State) {
    if !proposal_actions::writable(s) || s.proposals.resolution.locked() || s.proposals.actions.editor.is_some() || s.proposals.actions.launch_editor.is_some() { return; }
    let Some(p) = s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| Some(&p.id) == s.proposals.selected.as_ref())) else { return; };
    match reviewed(p) { Ok(r) => { s.proposals.resolution.review = Some(r); s.proposals.resolution.checked = false; }, Err(e) => s.proposals.resolution.error = Some(e) }
}
fn submit(s: &mut State) {
    if !proposal_actions::writable(s) || s.proposals.resolution.locked() || !s.proposals.resolution.checked { return; }
    let Some(r) = s.proposals.resolution.review.clone() else { return; };
    let Some(data) = &s.proposals.data else { return; };
    if let Err(error) = matching(&r, data).and_then(|p| if eligible(p) { Ok(()) } else { Err("Delivery changed. Close this review and check delivery again.".into()) }) { s.proposals.resolution.error = Some(error); return; }
    let j = s.proposals.resolution.journal.clone(); let original = s.proposals.actions.journal();
    s.proposals.resolution.busy = true;
    s.proposals.resolution.worker.request((s.port, j, original, r), |(port, j, original, r)| {
        proposal_actions::fresh_project(port, r.request["projectId"].as_str().ok_or("Missing project")?)?;
        // Re-read backend evidence immediately before the durable one-shot claim.
        let data = client::get(port, "/api/proposals").and_then(proposals::decode)?;
        if !eligible(matching(&r, &data)?) { return Err("Delivery changed before dispatch; no resolution was sent".into()); }
        let r = j.claim_with(r.request.clone(), &original, |retained| {
            if let Some(old) = retained {
                let launch = &r.request["launch"];
                if old.request["payload"]["action"] != "launch" || old.request["requestId"] != r.request["payload"]["requestId"] || old.request["projectId"] != launch["projectId"]
                    || ["id", "requestId", "prompt", "approach"].iter().any(|key| old.request["payload"][key] != launch["payload"][key]) {
                    return Err("Another or mismatched proposal operation is retained; inspect it first".into());
                }
            }
            Ok(())
        })?;
        let result = client::post(port, "/api/proposals", &r.request["payload"]).and_then(proposals::decode).and_then(|data| observe(&j, &original, &r, &data));
        if let Err(error) = result { j.receipt(request_id(&r.request)?, json!({"id":request_id(&r.request)?,"state":"unknown","updatedAt":wall(),"error":format!("{error}. Resolution may have completed. Retained context will not be resent; inspect refreshed proposals and Discord.")}))?; }
        load(&j)
    });
}
pub fn poll(s: &mut State, now: f64) -> bool {
    if s.demo { return false; }
    let mut changed = false;
    if let Some(result) = s.proposals.resolution.worker.take() {
        changed = true; let a = &mut s.proposals.resolution; a.busy = false; a.ready = true; a.next_check = now + 2.0;
        match result { Ok(r) => { a.record = r; a.error = None; if a.record.is_some() { a.review = None; a.checked = false; } }, Err(e) => { if let Ok(r) = a.journal.load() { a.record = r; } a.error = Some(e); } }
    }
    // Recovery uses GET evidence only. An absent or unresolved launch never
    // authorizes another POST, nor deletion of either durable journal.
    if now >= s.proposals.resolution.next_check && !s.proposals.resolution.busy && s.proposals.resolution.review.is_none()
        && s.proposals.actions.editor.is_none() && s.proposals.actions.launch_editor.is_none() {
        let j = s.proposals.resolution.journal.clone(); let original = s.proposals.actions.journal();
        s.proposals.resolution.busy = true;
        s.proposals.resolution.worker.request((s.port, j, original), |(port, j, original)| {
            let r = load(&j)?;
            if let Some(r) = &r { if !r.receipt.as_ref().is_some_and(|v| v["state"] == "succeeded") {
                let data = client::get(port, "/api/proposals").and_then(proposals::decode)?;
                observe(&j, &original, r, &data)?;
            } }
            load(&j)
        });
    }
    changed
}
fn dismiss(s: &mut State) {
    let a = &mut s.proposals.resolution; if a.busy { return; }
    let Some(r) = &a.record else { return; };
    if !a.dismiss_checked && !r.receipt.as_ref().is_some_and(|r| r["state"] == "succeeded") { a.dismiss_checked = true; return; }
    match request_id(&r.request).and_then(|id| a.journal.dismiss(id)) { Ok(()) => { a.record = None; a.error = None; a.dismiss_checked = false; }, Err(e) => a.error = Some(e) }
}
pub fn view(s: &State) -> El {
    let a = &s.proposals.resolution; let mut body = col().w_full().gap(8.0);
    if let Some(error) = &a.error { body = body.child(proposals::copy(s, error).key("proposal-resolution-error").role("alert")); }
    if let Some(r) = &a.record {
        let done = r.receipt.as_ref().is_some_and(|r| r["state"] == "succeeded");
        body = body.child(proposals::copy(s, if done { "Backend delivery guard explicitly resolved. This did not undo, cancel or finish any work. Original launch context remains separate." } else { "Resolution outcome uncertain. Both journals remain guarded. Refresh only observes evidence; resolution is never automatically repeated." }).key("proposal-resolution-status").role("status"));
        if let Some(error) = r.receipt.as_ref().and_then(|r| r["error"].as_str()) { body = body.child(proposals::copy(s, error).role("alert")); }
        body = body.child(button(s, "proposal-resolution-dismiss", if a.dismiss_checked { "I checked proposals and Discord; release local resolution guard" } else { "Dismiss local resolution result…" }, |s, _| dismiss(s)).disabled(a.busy))
            .child(proposals::copy(s, serde_json::to_string_pretty(&r.request).unwrap_or_default()).key("proposal-resolution-context"));
        if a.dismiss_checked { body = body.child(proposals::copy(s, "Check Discord and delivery status first. Removing this local record does not resolve the backend guard, undo or cancel work, or prove no dispatch. The original launch record is not removed.").role("alert")); }
    }
    if let Some(r) = &a.review {
        body = body.child(proposals::copy(s, "Check Discord and delivery status first. Only resolve if safe to allow another launch. This does not undo or cancel an already created session, and does not mean AI work is complete.").key("proposal-resolution-warning").role("alert"))
            .child(button(s, "proposal-resolution-checked", "I checked Discord and delivery status; safe to allow another launch", |s, _| s.proposals.resolution.checked = !s.proposals.resolution.checked).checked(a.checked).disabled(a.busy))
            .child(button(s, "proposal-resolution-submit", "Confirm backend guard resolution", |s, _| submit(s)).disabled(!a.checked || a.locked() || !proposal_actions::writable(s)))
            .child(button(s, "proposal-resolution-close", "Close resolution review (do not resolve)", |s, _| { s.proposals.resolution.review = None; s.proposals.resolution.checked = false; }).disabled(a.busy))
            .child(proposals::copy(s, serde_json::to_string_pretty(&r.request).unwrap_or_default()).key("proposal-resolution-review"));
    }
    body
}

#[cfg(test)] mod tests {
    use super::*;
    fn fixture() -> Value {
        let mut v = proposals::tests::fixture(); let p = &mut v["proposals"][0];
        p["launch"] = json!({"id":"33333333-3333-4333-8333-333333333333","proposalId":p["id"],"prompt":"Reviewed café prompt","approach":"plan","receipt":{"id":"33333333-3333-4333-8333-333333333333","state":"unknown","updatedAt":4,"messageIds":[]},"createdAt":3,"resolvedAt":null}); v
    }
    #[test] fn strict_resolution_uses_backend_uuid_not_new_local_uuid_and_retains_full_launch() {
        let data = proposals::decode(fixture()).unwrap(); let r = reviewed(&data.proposals[0]).unwrap(); validate(&r).unwrap();
        assert_ne!(r.request["requestId"], r.request["payload"]["requestId"]);
        assert_eq!(r.request["payload"].as_object().unwrap().len(), 4);
        assert_eq!(r.request["launch"]["payload"]["prompt"], "Reviewed café prompt");
        assert!(acknowledge(&r, &data).is_err());
        let mut bad = r.clone(); bad.request["payload"]["checked"] = false.into(); assert!(validate(&bad).is_err());
        let mut bad = r.clone(); bad.request["payload"]["requestId"] = r.request["requestId"].clone(); assert!(validate(&bad).is_err());
    }
    #[test] fn resolution_requires_exact_identity_and_positive_backend_evidence() {
        let mut v = fixture(); let r = reviewed(&proposals::decode(v.clone()).unwrap().proposals[0]).unwrap();
        v["proposals"][0]["launch"]["resolvedAt"] = 10.into();
        assert_eq!(acknowledge(&r, &proposals::decode(v.clone()).unwrap()).unwrap()["state"], "succeeded");
        for (key, value) in [("id", "44444444-4444-4444-8444-444444444444"), ("prompt", "Different"), ("approach", "implement")] {
            let mut bad = v.clone(); bad["proposals"][0]["launch"][key] = value.into();
            if key == "id" { bad["proposals"][0]["launch"]["receipt"]["id"] = value.into(); }
            assert!(acknowledge(&r, &proposals::decode(bad).unwrap()).is_err());
        }
        let mut bad = v.clone(); bad["proposals"][0]["projectId"] = "100000000000000101".into(); assert!(acknowledge(&r, &proposals::decode(bad).unwrap()).is_err());
        v["proposals"][0]["launch"] = Value::Null; assert!(acknowledge(&r, &proposals::decode(v).unwrap()).is_err());
    }
    #[test] fn only_unknown_or_failed_unresolved_launch_is_eligible() {
        for state in ["unknown", "failed", "submitted", "accepted", "dispatching"] {
            let mut v = fixture(); v["proposals"][0]["launch"]["receipt"]["state"] = state.into();
            let mut p = proposals::decode(v).unwrap().proposals.remove(0);
            assert_eq!(eligible(&p), matches!(state, "unknown" | "failed"));
            p.launch.as_mut().unwrap().resolved_at = Some(10); assert!(!eligible(&p));
        }
    }
}
