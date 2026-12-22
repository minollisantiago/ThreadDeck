//! First-open cache miss and reviewed manual collection. The backend has no
//! collection request UUID/lookup, so an unknown POST stays guarded across restart.
use crate::{State, calendar::{self, Request}, client, operation_journal::{Journal, Record, request_id}, session_controls::button};
use rune::{El, Latest, TextStyle, Tx, col};
use serde_json::{Value, json};

struct Outcome { record: Option<Record>, response: Option<(Request, calendar::Loaded)> }
pub struct Collection {
    journal: Journal, record: Option<Record>, worker: Latest<Result<Outcome, String>>,
    pub dispatching: bool, loading: bool, ready: bool, next_poll: f64, error: Option<String>,
    reviewed: Option<Request>, checked: bool, context: bool,
}
impl Collection {
    pub fn new(port: u16) -> Self { Self { journal: Journal::new("calendar-collections",port),record:None,worker:Latest::default(),dispatching:false,loading:false,ready:false,next_poll:0.0,error:None,reviewed:None,checked:false,context:false } }
}
fn wall() -> u64 { chrono::Utc::now().timestamp_millis().max(0) as u64 }
fn retained(r: &Record) -> Result<Request, String> {
    let id = request_id(&r.request)?;
    let payload: Request = serde_json::from_value(r.request["payload"].clone()).map_err(|e| format!("Invalid retained collection: {e}"))?;
    payload.validate()?;
    if r.request["operation"] != "refresh" || r.request["reviewedAt"].as_u64().is_none() || r.receipt.as_ref().is_some_and(|v| v["id"] != id || !matches!(v["state"].as_str(),Some("succeeded"|"unknown")) || v["updatedAt"].as_u64().is_none()) { return Err("Invalid retained collection metadata; collection stays guarded".into()); }
    Ok(payload)
}
fn load(j: &Journal) -> Result<Option<Record>,String> { let r=j.load()?; if let Some(r)=&r {retained(r)?;} Ok(r) }
pub fn writable(s: &State) -> bool {
    let c=&s.plugins.calendar_collection; let w=&s.plugins.calendar_view;
    !s.demo && calendar::allowed(s) && c.ready && !c.loading && !c.dispatching && c.record.is_none() && c.error.is_none() && !w.busy && !w.refreshing && w.saved.is_none() && w.request.is_some()
}
pub fn begin(s: &mut State, tx: &mut Tx) {
    if !writable(s) {return;} s.plugins.calendar_collection.reviewed=s.plugins.calendar_view.request.clone(); tx.focus("calendar-collection-cancel",true);
}
fn submit(s: &mut State) {
    if !writable(s) {return;} let c=&mut s.plugins.calendar_collection;
    let Some(payload)=c.reviewed.clone() else {return;};
    dispatch(s, payload, false);
}
// Wait for the cross-window guard to load. Consume this opportunity even if
// blocked, so dismissing an uncertain operation can never trigger a replay.
pub(super) fn start_initial(s: &mut State) -> bool {
    let c = &s.plugins.calendar_collection;
    if !c.ready || c.loading { return false; }
    if writable(s) && c.reviewed.is_none() && let Some(payload) = s.plugins.calendar_view.request.clone() {
        dispatch(s, payload, true);
    }
    true
}
fn dispatch(s: &mut State, payload: Request, initial: bool) {
    let c=&mut s.plugins.calendar_collection;
    if let Err(e)=payload.validate() {c.error=Some(e);return;}
    let request=json!({"requestId":uuid::Uuid::new_v4().to_string(),"operation":"refresh","reviewedAt":wall(),"origin":if initial {"first-open"} else {"manual"},"payload":payload});
    let j=c.journal.clone(); c.dispatching=true;
    c.worker.request((s.port,j,request,payload),move |(port,j,request,payload)| {
        let plugins=client::get(port,"/api/plugins").and_then(crate::plugins::decode)?;
        if !plugins.plugins.iter().any(|p|p.id=="calendar" && p.enabled && p.available) {return Err("Calendar is no longer enabled and available. Nothing was sent.".into());}
        let r=j.claim(request)?; let id=request_id(&r.request)?;
        let response=match client::post_timeout(port,"/api/plugins/calendar/refresh",&r.request["payload"],std::time::Duration::from_secs(15)).and_then(|raw|calendar::decode(raw,&payload,None)) {
            Ok(response)=>{j.receipt(id,json!({"id":id,"state":"succeeded","updatedAt":wall(),"meaning":"Refresh request acknowledged, not report completion"}))?;Some(response)},
            Err(e)=>{j.receipt(id,json!({"id":id,"state":"unknown","updatedAt":wall(),"error":format!("{e}. Collection may have started. No automatic refresh/retry; inspect read-only status and other clients before releasing the local guard.")}))?;None}
        };
        if initial && response.is_some() { j.dismiss(id)?; }
        Ok(Outcome {record:load(&j)?, response:response.map(|out| (payload, out))})
    });
}
pub fn poll(s: &mut State, now: f64) -> bool {
    if s.demo {return false;} let c=&mut s.plugins.calendar_collection; let mut changed=false;
    if let Some(result)=c.worker.take() {
        changed=true;c.dispatching=false;c.loading=false;c.ready=true;c.next_poll=now+2.0;
        match result {
            Ok(out)=>{c.record=out.record;c.error=None;if c.record.is_some(){c.reviewed=None;}
                if let Some((payload,out))=out.response {
                    if Some(&payload)==s.plugins.calendar_view.request.as_ref() && s.plugins.calendar_view.saved.is_none() {calendar::accept_collection(&mut s.plugins.calendar_view,out,now);}
                }
            },
            Err(e)=>{c.error=Some(e);if let Ok(record)=load(&c.journal){c.record=record;}}
        }
    }
    let c=&mut s.plugins.calendar_collection;
    if !c.loading && !c.dispatching && c.reviewed.is_none() && !c.checked && now>=c.next_poll {
        c.loading=true;let j=c.journal.clone();c.worker.request(j,|j|Ok(Outcome {record:load(&j)?,response:None}));
    }
    changed
}
fn dismiss(s: &mut State) {
    let c=&mut s.plugins.calendar_collection;if c.dispatching || c.loading{return;} let Some(r)=&c.record else{return;};
    if !c.checked && !r.receipt.as_ref().is_some_and(|v|v["state"]=="succeeded") {c.checked=true;return;}
    match request_id(&r.request).and_then(|id|c.journal.dismiss(id)) {Ok(())=>{c.record=None;c.checked=false;c.error=None;},Err(e)=>c.error=Some(e)}
}
pub fn status(s: &State) -> El {
    let c=&s.plugins.calendar_collection;let mut out=col().w_full().gap(8.0);
    if let Some(e)=&c.error {out=out.child(crate::proposals::copy(s,e).key("calendar-collection-error").role("alert"));}
    if let Some(r)=&c.record {
        let ack=r.receipt.as_ref().is_some_and(|v|v["state"]=="succeeded");
        out=out.child(crate::proposals::copy(s,if ack {"Refresh request acknowledged. This is not report completion. Read status to inspect retained results."} else {"Collection result uncertain. This backend has no request lookup. Inspect read-only status and other clients; no automatic refresh or resend."}).key("calendar-collection-status").role("status"));
        if let Some(e)=r.receipt.as_ref().and_then(|v|v["error"].as_str()) {out=out.child(crate::proposals::copy(s,e).role("alert"));}
        if let Ok(payload)=retained(r) {
            out=out.child(crate::proposals::copy(s,format!("Retained range: {} – {} · {} · projects {:?}",payload.from,payload.to,payload.timezone,payload.projects)))
                .child(button(s,"calendar-collection-read","Read retained range (never collect)",move |s,_|calendar::browse(s,payload.clone())).disabled(s.plugins.calendar_view.busy || c.dispatching));
        }
        out=out.child(button(s,"calendar-collection-dismiss",if c.checked {"I inspected status and other clients; release local guard"} else if ack {"Dismiss acknowledged collection request"} else {"Review releasing uncertain collection guard…"},|s,_|dismiss(s)).disabled(c.dispatching || c.loading))
            .child(button(s,"calendar-collection-context-toggle",if c.context {"Hide retained collection context"} else {"Inspect retained collection context"},|s,_|s.plugins.calendar_collection.context=!s.plugins.calendar_collection.context));
        if c.context {out=out.child(crate::proposals::copy(s,serde_json::to_string_pretty(r).unwrap_or_default()).key("calendar-collection-context"));}
        if c.checked {out=out.child(crate::proposals::copy(s,"Releasing this local guard does not cancel collection, undo work, remove reports or prove the request was not received.").role("alert"));}
    }
    out
}
pub fn review(s: &State) -> El {
    let c=&s.plugins.calendar_collection;let Some(r)=&c.reviewed else {return rune::el();};let t=s.preferences.theme();
    rune::el().key("calendar-collection-review").role("dialog").label("Review Calendar collection").absolute(0.0,0.0).w_full().h_full().center().fill(crate::appearance::hex("#000000").alpha(0.65)).focus_return("calendar-collect").modal_tx(true,|s: &mut State,_|{if !s.plugins.calendar_collection.dispatching{s.plugins.calendar_collection.reviewed=None;}})
        .child(col().w_full().max_w(620.0).padding(24.0).gap(16.0).fill(t.surface).border(1.0,t.rule).radius(12.0)
            .child(crate::proposals::copy(s,"Collect Calendar activity?").font(TextStyle::new(18.0,500.0)))
            .child(crate::proposals::copy(s,format!("{} – {} (inclusive)\nReporting timezone: {}\nProjects: {}",r.from,r.to,r.timezone,if r.projects.is_empty(){"All".into()}else{r.projects.join("\n")})).key("calendar-collection-reviewed-range"))
            .child(crate::proposals::copy(s,"This reads retained agent activity and Git evidence with WeekTrace and saves a new local report. No agent or model call is requested. Collection uses backend resources and may share an existing same-range job; another range can be rejected. Leaving this view does not cancel collection. A lost acknowledgement will not be automatically retried.").role("alert"))
            .child(button(s,"calendar-collection-confirm","Confirm collect reviewed range",|s,_|submit(s)).disabled(!writable(s)))
            .child(button(s,"calendar-collection-cancel","Cancel without collecting",|s,_|s.plugins.calendar_collection.reviewed=None).disabled(c.dispatching)))
}
pub(crate) fn reviewing(s:&State)->bool {s.plugins.calendar_collection.reviewed.is_some()}

#[cfg(test)] mod tests {
    use super::*;
    fn request() -> Value {json!({"requestId":uuid::Uuid::new_v4().to_string(),"operation":"refresh","reviewedAt":1000,"payload":{"from":"2026-12-06","to":"2026-12-12","timezone":"America/Bogota","projects":["/fixture/café"]}})}
    #[test] fn retained_collection_is_strict_and_keeps_exact_range_without_backend_uuid() {
        let request=request();let r=Record{request:request.clone(),receipt:None};let payload=retained(&r).unwrap();
        assert_eq!(payload.projects,vec!["/fixture/café"]);assert_eq!(payload.timezone,"America/Bogota");
        let value=serde_json::to_value(payload).unwrap();assert_eq!(value,request["payload"]);assert!(value.get("requestId").is_none());
        for (path,value) in [("/operation",json!("read")),("/payload/to",json!("2026-12-13")),("/payload/timezone",json!("invalid")),("/requestId",json!("invalid")),("/reviewedAt",Value::Null)] {
            let mut bad=request.clone();*bad.pointer_mut(path).unwrap()=value;assert!(retained(&Record{request:bad,receipt:None}).is_err(),"{path}");
        }
        let mut bad=request.clone();bad["payload"]["requestId"]=json!("local-uuid-not-backend-field");assert!(retained(&Record{request:bad,receipt:None}).is_err());
        for state in ["succeeded","unknown"] {let receipt=json!({"id":request["requestId"],"state":state,"updatedAt":1001});assert!(retained(&Record{request:request.clone(),receipt:Some(receipt)}).is_ok());}
        assert!(retained(&Record{request:request.clone(),receipt:Some(json!({"id":request["requestId"],"state":"completed","updatedAt":1001}))}).is_err());
    }
    #[test] fn refresh_stays_gated_for_saved_snapshots_and_existing_guards() {
        let mut s=crate::initial();s.demo=false;s.plugins.data=Some(crate::plugins::decode(json!({"plugins":[{"id":"calendar","enabled":true,"available":true,"reason":null,"timezone":"UTC"}]})).unwrap());
        s.plugins.calendar_collection.ready=true;s.plugins.calendar_view.request=Some(serde_json::from_value(request()["payload"].clone()).unwrap());
        assert!(writable(&s));s.plugins.calendar_view.saved=Some(uuid::Uuid::new_v4().to_string());assert!(!writable(&s));s.plugins.calendar_view.saved=None;
        s.plugins.calendar_view.refreshing=true;assert!(!writable(&s));s.plugins.calendar_view.refreshing=false;
        s.plugins.calendar_collection.record=Some(Record{request:request(),receipt:None});assert!(!writable(&s));
    }
}
