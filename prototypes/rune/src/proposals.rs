//! Published proposal evidence. Reading never launches or changes decisions.
use crate::{State, client, session_controls::button};
use rune::{El, Latest, ScrollSpec, TextEdit, TextStyle, Tx, col, row, text, text_input};
use serde::Deserialize;

pub const STATUSES: [(&str, &str); 6] = [("inbox", "Inbox"), ("all", "All"), ("progress", "In progress"), ("snoozed", "Snoozed"), ("done", "Done"), ("dismissed", "Dismissed")];
#[derive(Clone, Deserialize)]
pub struct Evidence { pub label: String, pub reference: String }
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt { pub id: String, pub state: String, pub thread_id: Option<String>, pub session_id: Option<String>, pub message_ids: Vec<String>, pub updated_at: u64, pub error: Option<String> }
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Launch { pub id: String, pub proposal_id: String, pub prompt: String, pub approach: String, pub receipt: Receipt, pub created_at: u64, pub resolved_at: Option<u64> }
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session { pub id: String, pub thread_id: String }
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub id: String, pub revision: String, pub project_id: String, pub key: String,
    pub title: String, pub summary: String, pub rationale: String, pub prompt: String,
    pub kind: String, pub effort: String, pub evidence: Vec<Evidence>, pub status: String,
    pub created_at: u64, pub reviewed_at: u64, pub updated_at: u64,
    pub snoozed_until: Option<u64>, pub decision_reason: String, pub session: Option<Session>, pub launch: Option<Launch>,
}
pub fn uuid(id: &str) -> bool { uuid::Uuid::parse_str(id).is_ok_and(|parsed| parsed.to_string() == id) }
fn bounded(value: &str, max: usize) -> bool { !value.trim().is_empty() && value.encode_utf16().count() <= max }
impl Proposal {
    pub fn pending(&self) -> bool { self.launch.as_ref().is_some_and(|l| l.resolved_at.is_none() && !(l.receipt.state == "submitted" && self.session.is_some())) }
    fn valid(&self) -> bool {
        uuid(&self.id) && uuid(&self.revision) && crate::identity::valid_id(&self.project_id)
            && bounded(&self.key, 160) && bounded(&self.title, 160) && bounded(&self.summary, 2000)
            && bounded(&self.rationale, 10_000) && bounded(&self.prompt, 40_000)
            && ["observed", "idea"].contains(&self.kind.as_str()) && ["small", "medium", "large", "explore"].contains(&self.effort.as_str())
            && STATUSES.iter().any(|(key, _)| *key != "all" && *key == self.status)
            && (1..=30).contains(&self.evidence.len()) && self.evidence.iter().all(|e| bounded(&e.label, 300) && bounded(&e.reference, 2000))
            && self.decision_reason.encode_utf16().count() <= 2000
            && self.session.as_ref().is_none_or(|s| !s.id.is_empty() && crate::identity::valid_id(&s.thread_id))
            && self.launch.as_ref().is_none_or(|l| uuid(&l.id) && l.proposal_id == self.id && l.receipt.id == l.id
                && ["plan", "investigate", "implement"].contains(&l.approach.as_str())
                && ["accepted", "creating", "publishing", "published", "transcribing", "dispatching", "submitted", "failed", "unknown"].contains(&l.receipt.state.as_str())
                && l.receipt.thread_id.as_ref().is_none_or(|id| crate::identity::valid_id(id))
                && l.receipt.session_id.as_ref().is_none_or(|id| !id.is_empty())
                && self.session.as_ref().is_none_or(|s| l.receipt.state != "submitted" || (l.receipt.thread_id.as_ref() == Some(&s.thread_id) && l.receipt.session_id.as_ref() == Some(&s.id))))
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory { pub proposals: Vec<Proposal>, pub reviewed_at: Option<u64> }
pub fn decode(value: serde_json::Value) -> Result<Inventory, String> {
    let data: Inventory = serde_json::from_value(value).map_err(|e| format!("Invalid proposal inventory: {e}"))?;
    let mut ids = std::collections::HashSet::new();
    if !data.proposals.iter().all(|p| p.valid() && ids.insert(p.id.clone())) { return Err("Invalid or duplicate proposal metadata; changes disabled".into()); }
    Ok(data)
}
pub struct Workspace {
    pub visible: bool, pub data: Option<Inventory>, pub worker: Latest<Result<Inventory, String>>,
    pub selected: Option<String>, pub error: Option<String>, pub busy: bool,
    pub fresh: Option<std::time::Instant>, next_refresh: f64, query: TextEdit,
    filter: &'static str, collapsed: std::collections::HashSet<String>,
    pub actions: crate::proposal_actions::Actions,
    pub link_error: Option<String>,
    link: Latest<Result<client::Session, String>>, linking: bool,
    pub delivery: crate::proposal_delivery::Delivery,
    pub resolution: crate::proposal_resolution::Resolution,
}
impl Workspace {
    pub fn new(port: u16) -> Self { Self { visible: false, data: None, worker: Latest::default(), selected: None, error: None, busy: false, fresh: None, next_refresh: 0.0, query: TextEdit::new(""), filter: "inbox", collapsed: Default::default(), actions: crate::proposal_actions::Actions::new(port), link_error: None, link: Latest::default(), linking: false, delivery: crate::proposal_delivery::Delivery::new(), resolution: crate::proposal_resolution::Resolution::new(port) } }
}
pub fn accept(s: &mut State, data: Inventory) {
    if !data.proposals.iter().any(|p| Some(&p.id) == s.proposals.selected.as_ref()) { s.proposals.selected = data.proposals.iter().find(|p| p.status == "inbox").or(data.proposals.first()).map(|p| p.id.clone()); }
    s.proposals.data = Some(data); s.proposals.error = None; s.proposals.fresh = Some(std::time::Instant::now());
}
fn confirmed_session(snapshot: client::Snapshot, project: &str, session: &Session, wall: u64) -> Result<client::Session, String> {
    if snapshot.health.as_deref() != Some("connected") || snapshot.last_success_at.is_none_or(|at| wall.saturating_sub(at) >= 75_000) { return Err("Fresh connected project inventory is required to open the linked session".into()); }
    let mut projects = snapshot.projects.into_iter().filter(|p| p.id == project && crate::identity::valid_id(&p.id));
    let p = projects.next().ok_or("Proposal project is not registered in fresh inventory")?;
    if projects.next().is_some() { return Err("Proposal project is ambiguous in inventory".into()); }
    let mut sessions = p.sessions.into_iter().filter(|s| s.id == session.id && s.thread_id.as_ref() == Some(&session.thread_id));
    let found = sessions.next().ok_or("Linked session/thread is not yet confirmed in fresh inventory. Refresh and inspect Discord; no conversation was synthesized.")?;
    if sessions.next().is_some() { return Err("Linked session is ambiguous in fresh inventory".into()); } Ok(found)
}
fn open_session(s: &mut State) {
    if s.demo || s.proposals.linking || !s.chat_header.connected() { return; }
    let Some(p) = s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| Some(&p.id) == s.proposals.selected.as_ref())) else { return; };
    let Some(session) = p.session.clone() else { return; }; let project = p.project_id.clone();
    s.proposals.linking = true; s.proposals.link_error = None;
    s.proposals.link.request((s.port, project, session), |(port, project, session)| {
        let snapshot = serde_json::from_value(client::get(port, "/api/snapshot")?).map_err(|e| e.to_string())?;
        let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        confirmed_session(snapshot, &project, &session, wall)
    });
}
pub fn refresh(s: &mut State) {
    if s.demo || s.proposals.busy || !s.chat_header.connected() { return; }
    s.proposals.busy = true; s.proposals.worker.request(s.port, |port| client::get(port, "/api/proposals").and_then(decode));
}
pub fn open(s: &mut State, tx: &mut Tx) {
    crate::reading::leave(s, tx); s.schedules.visible = false; s.proposals.visible = true;
    s.plugins.visible = false;
    refresh(s); tx.focus("proposals-refresh", true);
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = crate::proposal_actions::poll(s, now);
    changed |= crate::proposal_delivery::poll(s);
    changed |= crate::proposal_resolution::poll(s, now);
    if let Some(result) = s.proposals.link.take() {
        s.proposals.linking = false; changed = true;
        match result { Ok(session) => crate::open_thread(s, session, tx), Err(error) => s.proposals.link_error = Some(error) }
    }
    if let Some(result) = s.proposals.worker.take() {
        s.proposals.busy = false; s.proposals.next_refresh = now + 15.0; changed = true;
        match result {
            Ok(data) => {
                accept(s, data);
            }
            Err(e) => s.proposals.error = Some(e),
        }
    }
    if s.proposals.visible && !s.demo {
        if !s.proposals.busy && now >= s.proposals.next_refresh { refresh(s); }
        tx.wake_after(std::time::Duration::from_secs(1));
    }
    changed
}
pub fn copy(s: &State, value: impl Into<String>) -> El { text(value.into()).selectable(true).font(TextStyle::new(12.0, 400.0).lh(21.0)).color(s.preferences.theme().text).w_full().wrap() }
fn date(ms: u64) -> String { i64::try_from(ms).ok().and_then(chrono::DateTime::from_timestamp_millis).map(|d| d.with_timezone(&chrono::Local).format("%a, %b %-d %Y · %H:%M %Z").to_string()).unwrap_or_else(|| format!("Time unavailable ({ms})")) }
fn matches(s: &State, p: &Proposal) -> bool {
    let project = s.projects.iter().find(|project| project.id == p.project_id).map_or(p.project_id.as_str(), |project| project.name.as_str());
    format!("{} {} {project}", p.title, p.summary).to_lowercase().contains(&s.proposals.query.text.trim().to_lowercase())
}
fn evidence(s: &State, index: usize, e: &Evidence) -> El {
    let reference = copy(s, &e.reference);
    let reference = if let Some(url) = crate::rich_text::safe_link(&e.reference).filter(|_| !e.reference.chars().any(char::is_control)) {
        // No fetch, embedded browser, shell command or custom protocol. Only an
        // explicit keyboard/pointer activation may open the validated HTTP URL.
        let target = url.to_string();
        rune::el().key(format!("proposal-evidence-link-{index}")).role("link").label(format!("Open {} in browser: {}", e.label, e.reference))
            .focusable(true).focus_ring(2.0, 2.0, s.preferences.theme().ink).w_full().padding(4.0)
            .child(reference.color(s.preferences.theme().ink))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.proposals.link_error = None;
                if let Err(error) = tx.open_url_then(&target, |s: &mut State, result, _| {
                    if let Err(error) = result { s.proposals.link_error = Some(format!("Could not open evidence link: {error}")); }
                }) { s.proposals.link_error = Some(format!("Could not open evidence link: {error}")); }
            })
    } else { reference };
    col().key(format!("proposal-evidence-{index}")).w_full().gap(4.0).child(copy(s, &e.label)).child(reference)
}
pub fn sidebar(s: &State) -> El {
    let w = &s.proposals; let t = s.preferences.theme();
    let mut filters = row().w_full().gap(6.0).wrap();
    for (key, label) in STATUSES { filters = filters.child(button(s, &format!("proposal-filter-{key}"), label, move |s, _| {
        s.proposals.filter = key;
        if let Some(p) = s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| (key == "all" || p.status == key) && matches(s, p))) { s.proposals.selected = Some(p.id.clone()); }
    }).checked(w.filter == key)); }
    let mut list = col().w_full().grow(1.0).min_h(0.0).gap(10.0).scroll(ScrollSpec::default()); let mut count = 0;
    if let Some(data) = &w.data {
        let mut projects: Vec<_> = s.projects.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
        for p in &data.proposals { if !projects.iter().any(|(id, _)| id == &p.project_id) { projects.push((p.project_id.clone(), format!("Unregistered project {}", p.project_id))); } }
        for (id, name) in projects {
            let proposals: Vec<_> = data.proposals.iter().filter(|p| p.project_id == id && (w.filter == "all" || p.status == w.filter) && matches(s, p)).collect();
            if proposals.is_empty() { continue; } count += proposals.len();
            let collapsed = w.collapsed.contains(&id); let target = id.clone();
            let mut group = col().key(format!("proposal-project-{id}")).w_full().gap(4.0).child(button(s, &format!("proposal-group-{id}"), &format!("# {name} · {} proposals", proposals.len()), move |s, _| { if !s.proposals.collapsed.remove(&target) { s.proposals.collapsed.insert(target.clone()); } }).expanded(!collapsed).controls(format!("proposal-rows-{id}")));
            if !collapsed { let mut rows = col().key(format!("proposal-rows-{id}")).w_full().gap(4.0); for p in proposals { let id = p.id.clone(); rows = rows.child(button(s, &format!("proposal-{id}"), &format!("{} · {}", p.title, p.status), move |s, _| s.proposals.selected = Some(id.clone())).checked(w.selected.as_ref() == Some(&p.id))); } group = group.child(rows); }
            list = list.child(group);
        }
    }
    if count == 0 { list = list.child(copy(s, if w.busy && w.data.is_none() { "Loading proposals…" } else if w.data.is_none() { "Proposals unavailable. Connect and refresh." } else { "No matching proposals." }).role("status")); }
    col().key("proposals-sidebar").w(430.0).h_full().padding(16.0).gap(12.0).fill(t.surface).radius(14.0).border(1.0, t.rule)
        .child(copy(s, "Project proposals").font(TextStyle::new(16.0, 500.0)))
        .child(text_input(&w.query, TextStyle::new(12.0, 400.0)).key("proposal-search").label("Search projects or proposals").placeholder("Search projects or proposals…", t.subtle).single_line().w_full().h(36.0).padding(8.0).fill(t.row).color(t.text).radius(6.0).focus_ring(2.0, 2.0, t.ink).on_edit(|s: &mut State| &mut s.proposals.query))
        .child(filters).child(list).child(copy(s, w.data.as_ref().and_then(|d| d.reviewed_at).map_or("No discovery review yet".into(), |at| format!("Last review: {}", date(at)))).color(t.subtle))
}
pub fn view(s: &State) -> El {
    let w = &s.proposals; let t = s.preferences.theme();
    let mut body = col().key("proposals-document").w_full().grow(1.0).min_h(0.0).padding(24.0).gap(16.0).scroll(ScrollSpec::default());
    if s.detached || s.preferences.sidebar_hidden { body = body.child(sidebar(s).w_full().h(250.0)); }
    if w.resolution.visible() { body = body.child(crate::proposal_resolution::view(s)); }
    body = body.child(crate::proposal_actions::status(s));
    if let Some(error) = &w.link_error { body = body.child(copy(s, error).key("proposal-link-error").role("alert").color(t.danger)); }
    if let Some(error) = &w.delivery.error { body = body.child(copy(s, error).key("proposal-delivery-error").role("alert").color(t.danger)); }
    if !s.chat_header.connected() { body = body.child(copy(s, "Connect the local bridge to load proposals. Displayed evidence may be stale.").role("status")); }
    if let Some(error) = &w.error { body = body.child(copy(s, format!("Proposals unavailable: {error}. Displayed inventory may be stale; refresh before deciding.")).key("proposals-error").role("alert").color(t.danger)); }
    if let Some(p) = w.data.as_ref().and_then(|d| d.proposals.iter().find(|p| Some(&p.id) == w.selected.as_ref())) {
        let project = s.projects.iter().find(|project| project.id == p.project_id);
        if p.pending() { body = body.child(button(s, "proposal-check-delivery", "Check delivery status (never relaunch)", |s, _| crate::proposal_delivery::check(s)).disabled(w.delivery.busy || w.actions.busy || !s.chat_header.connected())); }
        if crate::proposal_resolution::eligible(p) { body = body.child(button(s, "proposal-resolve", "Review resolving backend delivery guard…", |s, _| crate::proposal_resolution::begin(s)).disabled(!crate::proposal_actions::writable(s) || w.actions.busy || project.is_none())); }
        body = body.child(copy(s, format!("PROPOSAL · {} · Reviewed {}", p.status, date(p.reviewed_at))))
            .child(copy(s, &p.title).key("proposal-title").font(TextStyle::new(20.0, 500.0)))
            .child(copy(s, &p.summary).key("proposal-summary"))
            .child(copy(s, format!("Project: {}\nKind: {} · Effort: {}", project.map_or(p.project_id.as_str(), |p| p.name.as_str()), p.kind, p.effort)));
        if project.is_none() { body = body.child(copy(s, "This project is not in connected inventory. Session launch must remain disabled.").role("alert")); }
        if p.status == "snoozed" { body = body.child(copy(s, format!("Snoozed until {}. Returns to inbox automatically.", p.snoozed_until.map_or("Time unavailable".into(), date))).key("proposal-snooze")); }
        if p.status == "done" { body = body.child(copy(s, "Marked done by you, not inferred from agent activity.")); }
        if !p.decision_reason.is_empty() { body = body.child(copy(s, format!("Decision note: {}", p.decision_reason)).key("proposal-decision")); }
        body = body.child(copy(s, "Why consider this?").font(TextStyle::new(14.0, 500.0))).child(copy(s, &p.rationale).key("proposal-rationale"))
            .child(copy(s, "Evidence and starting points").font(TextStyle::new(14.0, 500.0)));
        for (i, item) in p.evidence.iter().enumerate() { body = body.child(evidence(s, i, item)); }
        body = body.child(copy(s, if p.kind == "idea" { "A product exploration, not a validated requirement." } else { "Verify the cited evidence before changing code; an opportunity is not necessarily a confirmed defect." }).color(t.subtle))
            .child(copy(s, "Starting / submitted prompt").font(TextStyle::new(14.0, 500.0)))
            .child(copy(s, p.launch.as_ref().filter(|l| l.resolved_at.is_none()).map_or(p.prompt.as_str(), |l| l.prompt.as_str())).key("proposal-instruction"));
        if let Some(l) = &p.launch {
            body = body.child(copy(s, format!("Launch {} · {} · {}\nCreated {} · Resolved: {}\nReceipt updated {} · {} published messages", l.id, l.approach, l.receipt.state, date(l.created_at), l.resolved_at.map_or("Not resolved".into(), date), date(l.receipt.updated_at), l.receipt.message_ids.len())).key("proposal-delivery"));
            if let Some(error) = &l.receipt.error { body = body.child(copy(s, error).role("alert").color(t.danger)); }
            if p.pending() { body = body.child(copy(s, "Delivery is guarded. Do not start duplicate work. Inspect Discord and reconcile before resolving uncertainty.").role("status")); }
        }
        if let Some(session) = &p.session { body = body.child(copy(s, format!("Linked session: {}\nThread: {}\nContinue this conversation instead of starting duplicate work.", session.id, session.thread_id)).key("proposal-session"))
            .child(button(s, "proposal-open-session", "Open verified linked session", |s, _| open_session(s)).disabled(w.linking || !s.chat_header.connected() || project.is_none())); }
        let disabled = !crate::proposal_actions::writable(s) || w.actions.locked() || p.pending() || project.is_none();
        let mut actions = row().w_full().gap(8.0).wrap();
        if p.status == "inbox" && p.session.is_none() { actions = actions.child(button(s, "proposal-start-session", "Review starting session…", |s, tx| crate::proposal_launch::begin(s, tx)).disabled(disabled)); }
        for (status, label) in if p.status == "inbox" { vec![("snoozed", "Snooze for 24 hours…"), ("dismissed", "Dismiss proposal…")] } else if p.status == "progress" { vec![("done", "Mark done…")] } else { vec![("inbox", "Return to inbox…")] } {
            actions = actions.child(button(s, &format!("proposal-decide-{status}"), label, move |s, tx| crate::proposal_actions::begin(s, status, tx)).disabled(disabled));
        }
        body = body.child(actions);
        body = body.child(copy(s, format!("Created {} · Updated {}\nProposal {} · revision {}", date(p.created_at), date(p.updated_at), p.id, p.revision)).color(t.subtle));
    } else { body = body.child(copy(s, "Select a proposal to review its full evidence and starting prompt. Reading never starts an agent.").role("status")); }
    col().key("proposals-workspace").grow(1.0).min_w(0.0).h_full().fill(t.surface).radius(14.0).border(1.0, t.rule)
        .child(row().w_full().padding(16.0).gap(8.0).wrap().child(copy(s, "Project proposals").font(TextStyle::new(16.0, 500.0)).grow(1.0))
            .child(button(s, "proposals-refresh", "Refresh proposals", |s, _| refresh(s)).disabled(w.busy || !s.chat_header.connected()))
            .child(button(s, "proposals-close", "Return to conversation", |s, tx| { s.proposals.visible = false; crate::reading::restore(s, tx); })))
        .child(body)
}

#[cfg(test)] pub(crate) mod tests {
    use super::*;
    pub(crate) fn fixture() -> serde_json::Value { serde_json::json!({"proposals":[{
        "id":"22222222-2222-4222-8222-222222222222", "revision":"11111111-1111-4111-8111-111111111111", "projectId":"100000000000000100", "key":"synthetic",
        "title":"Native proposal café", "summary":"Full summary", "rationale":"Full rationale", "prompt":"Full starting prompt", "kind":"idea", "effort":"explore", "status":"inbox",
        "evidence":[{"label":"Code", "reference":"src/fixture.ts:17"}], "createdAt":1,"reviewedAt":2,"updatedAt":3,"snoozedUntil":null,"decisionReason":"Retained note","session":null,"launch":null
    }],"reviewedAt":2}) }
    #[test] fn preserves_full_contract_and_rejects_unknown_or_duplicate_records() {
        let p = decode(fixture()).unwrap().proposals.remove(0);
        assert_eq!(p.evidence[0].reference, "src/fixture.ts:17"); assert_eq!(p.prompt, "Full starting prompt"); assert!(!p.pending());
        let mut bad = fixture(); bad["proposals"][0]["status"] = "complete".into(); assert!(decode(bad).is_err());
        let mut bad = fixture(); bad["proposals"][0]["revision"] = "invalid".into(); assert!(decode(bad).is_err());
        let mut bad = fixture(); let p = bad["proposals"][0].clone(); bad["proposals"].as_array_mut().unwrap().push(p); assert!(decode(bad).is_err());
    }
    #[test] fn guarded_launch_preserves_approach_prompt_and_receipt_identity() {
        let mut value = fixture(); let p = &mut value["proposals"][0];
        p["launch"] = serde_json::json!({"id":"11111111-1111-4111-8111-111111111111","proposalId":p["id"],"prompt":"Reviewed prompt","approach":"investigate","receipt":{"id":"11111111-1111-4111-8111-111111111111","state":"unknown","messageIds":[],"updatedAt":3},"createdAt":2,"resolvedAt":null});
        let p = decode(value.clone()).unwrap().proposals.remove(0); assert!(p.pending()); assert_eq!(p.launch.unwrap().prompt, "Reviewed prompt");
        let mut submitted = value.clone();
        submitted["proposals"][0]["session"] = serde_json::json!({"id":"ses_expected","threadId":"1580548865910898688"});
        submitted["proposals"][0]["launch"]["receipt"]["state"] = "submitted".into();
        submitted["proposals"][0]["launch"]["receipt"]["threadId"] = "1580548865910898688".into();
        submitted["proposals"][0]["launch"]["receipt"]["sessionId"] = "ses_different".into();
        assert!(decode(submitted.clone()).is_err());
        submitted["proposals"][0]["launch"]["receipt"]["sessionId"] = "ses_expected".into();
        assert!(!decode(submitted).unwrap().proposals[0].pending());
        value["proposals"][0]["launch"]["receipt"]["id"] = uuid::Uuid::new_v4().to_string().into(); assert!(decode(value).is_err());
    }
    #[test] fn evidence_renders_inert_in_dark_light_and_hidden_sidebar_without_sending() {
        for (light, hidden) in [(false, false), (true, false), (false, true)] {
            let mut s = crate::initial(); s.demo = true; s.proposals.visible = true; s.proposals.data = Some(decode(fixture()).unwrap());
            s.proposals.selected = s.proposals.data.as_ref().unwrap().proposals.first().map(|p| p.id.clone());
            s.preferences.sidebar_hidden = hidden;
            if light { s.preferences.mode = crate::appearance::Mode::Light; }
            let mut rt = rune::Runtime::new(s, |s, _| if s.preferences.sidebar_hidden { view(s) } else { row().w_full().h_full().child(sidebar(s)).child(view(s)) }, (1080.0, 800.0), rune::Env::new(!light, 1.0));
            for _ in 0..3 { rt.frame(0.016); }
            for key in ["proposals-sidebar", "proposal-title", "proposal-rationale", "proposal-evidence-0", "proposal-instruction"] { assert!(rt.find(key).is_some(), "{key}"); }
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test] fn only_safe_http_evidence_has_a_keyboard_link_without_fetching() {
        let mut s = crate::initial(); s.demo = true; s.proposals.visible = true;
        let mut data = fixture(); data["proposals"][0]["evidence"] = serde_json::json!([
            {"label":"HTTP", "reference":"http://example.com/evidence?q=caf%C3%A9"},
            {"label":"HTTPS", "reference":"https://example.com/evidence#L17"},
            {"label":"Code", "reference":"src/code.ts:17"},
            {"label":"Script", "reference":"javascript:alert(1)"},
            {"label":"Credentials", "reference":"https://user:secret@example.com"},
            {"label":"Local file", "reference":"file:///C:/private.txt"},
            {"label":"Control characters", "reference":"https://example.com/\npath"}]);
        s.proposals.data = Some(decode(data).unwrap()); s.proposals.selected = Some("22222222-2222-4222-8222-222222222222".into());
        let mut rt = rune::Runtime::new(s, |s, _| view(s), (1080.0, 800.0), rune::Env::new(true, 1.0));
        for _ in 0..3 { rt.frame(0.016); }
        for i in 0..7 { assert!(rt.find(&format!("proposal-evidence-{i}")).is_some()); assert_eq!(rt.find(&format!("proposal-evidence-link-{i}")).is_some(), i < 2); }
        assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn session_navigation_requires_a_fresh_unique_exact_registered_project_match() {
        let project = "100000000000000100"; let thread = "1580548865910898688";
        let session = Session { id: "ses_fixture".into(), thread_id: thread.into() };
        let value = serde_json::json!({"health":"connected","lastSuccessAt":1000,"projects":[{"id":project,"name":"Fixture","sessions":[{"id":"ses_fixture","threadId":thread,"title":"Confirmed title","status":"idle"}]}]});
        let decode = |v| serde_json::from_value::<client::Snapshot>(v).unwrap();
        assert_eq!(confirmed_session(decode(value.clone()), project, &session, 2000).unwrap().title, "Confirmed title");
        assert!(confirmed_session(decode(value.clone()), project, &session, 76000).is_err());
        for (key, bad) in [("health", serde_json::json!("stale")), ("lastSuccessAt", serde_json::Value::Null)] {
            let mut v = value.clone(); v[key] = bad; assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
        }
        let mut v = value.clone(); v["projects"][0]["sessions"][0]["id"] = "ses_different".into(); assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
        let mut v = value.clone(); v["projects"][0]["sessions"][0]["threadId"] = "1580548865910898689".into(); assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
        let mut v = value.clone(); v["projects"][0]["id"] = "100000000000000101".into(); assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
        let mut v = value.clone(); let duplicate = v["projects"][0].clone(); v["projects"].as_array_mut().unwrap().push(duplicate); assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
        let mut v = value; let duplicate = v["projects"][0]["sessions"][0].clone(); v["projects"][0]["sessions"].as_array_mut().unwrap().push(duplicate); assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
    }
}
