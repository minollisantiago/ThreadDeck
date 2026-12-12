//! Explicit reviewed starting prompt, approach and revision. No prefix duplication:
//! the backend adds the approach instruction exactly once, after reservation.
use crate::{State, proposal_actions, proposals::{self, Proposal}, session_controls::button};
use rune::{El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text_input};
use serde_json::{Value, json};

pub const APPROACHES: [(&str, &str, &str); 3] = [
    ("plan", "Plan first", "Inspect evidence and propose a focused scope before implementing."),
    ("investigate", "Investigate only", "Verify evidence and report findings; do not change code."),
    ("implement", "Implement scoped change", "Verify evidence; implement only the reviewed scope and ask before expanding it."),
];
pub struct Editor {
    original: Proposal, prompt: TextEdit, approach: Option<&'static str>, reviewed: bool,
    pub operation_id: Option<String>, discard: bool, error: Option<String>,
}
impl Editor {
    fn new(original: Proposal) -> Self { Self { prompt: TextEdit::new(&original.prompt), original, approach: None, reviewed: false, operation_id: None, discard: false, error: None } }
    fn request(&self, id: &str) -> Result<Value, String> {
        if !self.reviewed { return Err("Explicitly confirm that you reviewed the project, approach and full prompt".into()); }
        let approach = self.approach.filter(|a| APPROACHES.iter().any(|(key, _, _)| key == a)).ok_or("Choose an explicit approach")?;
        let prompt = self.prompt.text.trim();
        if prompt.is_empty() || prompt.encode_utf16().count() > 40_000 { return Err("Enter a starting prompt of 1–40000 UTF-16 code units".into()); }
        if self.original.status != "inbox" || self.original.session.is_some() || self.original.pending() || !proposals::uuid(id) { return Err("This proposal cannot start a new session; inspect its existing delivery or conversation".into()); }
        Ok(json!({"action":"launch","id":self.original.id,"revision":self.original.revision,"requestId":id,"prompt":prompt,"approach":approach}))
    }
}
pub fn begin(s: &mut State, tx: &mut Tx) {
    if !proposal_actions::writable(s) || s.proposals.actions.locked() || s.proposals.actions.editor.is_some() || s.proposals.actions.launch_editor.is_some() { return; }
    let Some(p) = s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| Some(&p.id) == s.proposals.selected.as_ref()))
        .filter(|p| p.status == "inbox" && p.session.is_none() && !p.pending() && s.projects.iter().any(|project| project.id == p.project_id)).cloned() else { return; };
    s.proposals.actions.launch_editor = Some(Editor::new(p)); tx.focus("proposal-launch-prompt", true);
}
fn save(s: &mut State) {
    if !proposal_actions::writable(s) || s.proposals.actions.locked() { return; }
    let Some(e) = &s.proposals.actions.launch_editor else { return; }; if e.operation_id.is_some() { return; }
    let result = e.request(&uuid::Uuid::new_v4().to_string()).and_then(|request| {
        if s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| p.id == e.original.id)).is_none_or(|p| p.revision != e.original.revision || p.status != "inbox" || p.session.is_some() || p.pending()) { return Err("Proposal changed. Reviewed fields retained, not silently rebased. Close and review the refreshed evidence before another launch.".into()); }
        Ok((e.original.project_id.clone(), request))
    });
    match result {
        Ok((project, request)) => { if let Some(id) = proposal_actions::submit(s, project, request) { s.proposals.actions.launch_editor.as_mut().unwrap().operation_id = Some(id); } }
        Err(e) => s.proposals.actions.launch_editor.as_mut().unwrap().error = Some(e),
    }
}
fn durable(s: &State) -> bool {
    s.proposals.actions.launch_editor.as_ref().and_then(|e| e.operation_id.as_deref()).is_some_and(|id| s.proposals.actions.record.as_ref().is_some_and(|r| r.request["requestId"].as_str() == Some(id)))
}
fn close(s: &mut State) {
    if s.proposals.actions.busy { return; } let saved = durable(s);
    if let Some(e) = &mut s.proposals.actions.launch_editor {
        if saved || e.discard { s.proposals.actions.launch_editor = None; } else { e.discard = true; }
    }
}
pub fn can_close(s: &mut State, tx: &mut Tx) -> bool {
    if s.proposals.actions.launch_editor.is_none() || durable(s) { return true; }
    s.proposals.visible = true; s.schedules.visible = false;
    s.plugins.visible = false;
    s.proposals.actions.launch_editor.as_mut().unwrap().error = Some("Close/discard this reviewed launch editor explicitly before closing the window. Unsaved prompt and approach are retained here.".into());
    tx.focus("proposal-launch-close", true); false
}
pub fn modal(s: &State) -> El {
    let a = &s.proposals.actions; let Some(e) = &a.launch_editor else { return el(); }; let t = s.preferences.theme();
    let disabled = a.busy || e.operation_id.is_some();
    let project = s.projects.iter().find(|p| p.id == e.original.project_id).map_or(e.original.project_id.as_str(), |p| p.name.as_str());
    let mut body = col().w_full().gap(12.0).child(proposals::copy(s, format!("Start from this proposal\n# {project} · {}", e.original.title)).font(TextStyle::new(18.0, 500.0)))
        .child(proposals::copy(s, "Creates a real agent session and Discord thread in this registered project. Existing conversation drafts are not changed. Delivery is not AI completion.").role("alert"));
    let mut approaches = row().w_full().gap(8.0).wrap();
    for (key, label, _) in APPROACHES { approaches = approaches.child(button(s, &format!("proposal-approach-{key}"), label, move |s, _| {
        if let Some(e) = &mut s.proposals.actions.launch_editor { e.approach = Some(key); e.reviewed = false; }
    }).checked(e.approach == Some(key)).disabled(disabled)); }
    body = body.child(proposals::copy(s, "Choose an approach (required)")).child(approaches);
    if let Some((_, _, instruction)) = APPROACHES.iter().find(|(key, _, _)| Some(*key) == e.approach) { body = body.child(proposals::copy(s, *instruction)); }
    body = body.child(proposals::copy(s, "Full initial prompt (required, at most 40000 UTF-16 code units)"))
        .child(text_input(&e.prompt, TextStyle::new(12.0, 400.0).lh(21.0)).key("proposal-launch-prompt").label("Full initial prompt (required)").w_full().h(240.0).padding(8.0).fill(t.row).color(t.text).focus_ring(2.0, 2.0, t.ink).disabled(disabled)
            .on_edit(|s: &mut State| { let e = s.proposals.actions.launch_editor.as_mut().unwrap(); e.reviewed = false; &mut e.prompt }))
        .child(button(s, "proposal-launch-reviewed", "I reviewed this project, approach and full prompt", |s, _| { if let Some(e) = &mut s.proposals.actions.launch_editor { e.reviewed = !e.reviewed; } }).checked(e.reviewed).disabled(disabled))
        .child(row().gap(8.0).wrap().child(button(s, "proposal-launch-close", if e.discard { "Confirm discard reviewed fields" } else { "Close launch editor" }, |s, _| close(s)).disabled(a.busy))
            .child(button(s, "proposal-launch-submit", "Start real session once", |s, _| save(s)).disabled(disabled || a.locked() || !proposal_actions::writable(s) || !e.reviewed || e.approach.is_none())));
    if let Some(error) = e.error.as_ref().or(a.error.as_ref()) { body = body.child(proposals::copy(s, error).key("proposal-launch-error").role("alert").color(t.danger)); }
    if e.operation_id.is_some() { body = body.child(proposals::copy(s, "Submitted once. Close to inspect the durable reviewed payload and delivery status. This editor cannot submit again.").role("status")); }
    if e.discard { body = body.child(proposals::copy(s, "Discard unsaved launch prompt and approach? Already dispatched work is not undone or cancelled.").role("alert"))
        .child(button(s, "proposal-launch-keep", "Keep reviewing", |s, _| s.proposals.actions.launch_editor.as_mut().unwrap().discard = false)); }
    el().key("proposal-launch-dialog").role("dialog").label("Review real proposal session launch").absolute(0.0, 0.0).w_full().h_full().padding(24.0).center().fill(crate::appearance::hex("#000000").alpha(0.65)).focus_return("proposals-refresh").modal_tx(true, |s, _| close(s))
        .child(col().w_full().max_w(760.0).max_h(800.0).padding(24.0).radius(14.0).fill(t.surface).border(1.0, t.rule).scroll(ScrollSpec::default()).child(body))
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn launch_requires_explicit_review_approach_and_bounded_unprefixed_prompt() {
        let p = proposals::decode(proposals::tests::fixture()).unwrap().proposals.remove(0); let mut e = Editor::new(p); let id = uuid::Uuid::new_v4().to_string();
        assert!(e.request(&id).is_err()); e.reviewed = true; assert!(e.request(&id).is_err());
        e.approach = Some("investigate"); let r = e.request(&id).unwrap();
        assert_eq!(r["prompt"], "Full starting prompt"); assert_eq!(r["approach"], "investigate"); assert_eq!(r["requestId"], id); assert_eq!(r.as_object().unwrap().len(), 6);
        e.prompt = TextEdit::new("🦀".repeat(20_001)); assert!(e.request(&id).is_err());
        e.prompt = TextEdit::new("   "); assert!(e.request(&id).is_err());
        e.prompt = TextEdit::new("Reviewed"); e.original.status = "progress".into(); assert!(e.request(&id).is_err());
    }
}
