//! Explicit bridge operation lookup, never a launch retry. Normal inventory GETs
//! do not reconcile bridge receipts and reopening this workspace performs no POST.
use crate::{State, client, operation_journal::Record, proposal_actions, proposals};
use rune::Latest;
use serde_json::json;

pub struct Delivery { worker: Latest<Result<proposals::Inventory, String>>, pub busy: bool, pub error: Option<String> }
impl Delivery { pub fn new() -> Self { Self { worker: Latest::default(), busy: false, error: None } } }
pub fn check(s: &mut State) {
    if s.demo || s.proposals.delivery.busy || s.proposals.actions.busy || s.proposals.resolution.busy || !s.chat_header.connected() { return; }
    let Some(p) = s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| Some(&p.id) == s.proposals.selected.as_ref())) else { return; };
    let Some(l) = p.launch.as_ref().filter(|l| l.resolved_at.is_none()) else { return; };
    let expected = Record { request: json!({"requestId":l.id,"projectId":p.project_id,"payload":{"action":"launch","id":p.id,"revision":p.revision,"requestId":l.id,"prompt":l.prompt,"approach":l.approach}}), receipt: None };
    let project = p.project_id.clone();
    let request = json!({"action":"reconcile","id":p.id,"requestId":l.id});
    let journal = s.proposals.actions.journal();
    s.proposals.delivery.busy = true; s.proposals.delivery.error = None;
    s.proposals.delivery.worker.request((s.port, project, journal, expected, request), |(port, project, journal, expected, request)| {
        proposal_actions::fresh_project(port, &project)?;
        // This strict POST only invokes the bridge's operation lookup. It cannot
        // reserve a launch or call submit, even when the bridge knows no receipt.
        let inventory = client::post(port, "/api/proposals", &request).and_then(proposals::decode)?;
        proposal_actions::observe_launch(&journal, &expected, &inventory)?; Ok(inventory)
    });
}
pub fn poll(s: &mut State) -> bool {
    let Some(result) = s.proposals.delivery.worker.take() else { return false; };
    s.proposals.delivery.busy = false;
    match result { Ok(data) => { proposals::accept(s, data); s.proposals.delivery.error = None; }, Err(error) => s.proposals.delivery.error = Some(format!("Could not check delivery: {error}. Existing guard and reviewed fields are retained; no session was launched.")) }
    true
}
