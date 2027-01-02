//! First-party settings only. Listing never activates a plugin runtime; only
//! explicit strict enable/disable requests mutate settings. No dynamic code host.
use crate::{State, client, operation_journal::{Journal, Record, request_id}, session_controls::button};
use rune::{El, Latest, ScrollSpec, TextStyle, Tx, col, row};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Deserialize)]
pub struct Plugin { pub id: String, pub enabled: bool, pub available: bool, pub reason: Option<String>, pub timezone: String }
#[derive(Clone, Deserialize)]
pub struct Inventory { pub plugins: Vec<Plugin> }
pub fn decode(value: Value) -> Result<Inventory, String> {
    let data: Inventory = serde_json::from_value(value).map_err(|e| format!("Invalid plugin settings: {e}"))?;
    let mut seen = std::collections::HashSet::new();
    if data.plugins.iter().any(|p| !matches!(p.id.as_str(), "calendar" | "voice") || !seen.insert(&p.id) || p.timezone.trim().is_empty()) { return Err("Unsupported or duplicate plugin metadata; settings changes disabled".into()); }
    Ok(data)
}
struct Outcome { data: Option<Inventory>, record: Option<Record> }
pub struct Workspace {
    pub calendar_view: crate::calendar::Workspace,
    pub calendar_collection: crate::calendar_collection::Collection,
    pub visible: bool, pub data: Option<Inventory>, worker: Latest<Result<Outcome, String>>,
    journal: Journal, record: Option<Record>, busy: bool, ready: bool, error: Option<String>,
    review: Option<bool>, dismiss_checked: bool, next_check: f64, fresh: Option<std::time::Instant>,
}
impl Workspace {
    pub fn new(port: u16) -> Self { Self { calendar_collection: crate::calendar_collection::Collection::new(port), calendar_view: crate::calendar::Workspace::new(), visible: false, data: None, worker: Latest::default(), journal: Journal::new("plugin-settings", port), record: None, busy: false, ready: false, error: None, review: None, dismiss_checked: false, next_check: 0.0, fresh: None } }
    pub fn calendar(&self) -> Option<&Plugin> { self.data.as_ref()?.plugins.iter().find(|p| p.id == "calendar") }
    pub fn voice(&self) -> Option<&Plugin> { self.data.as_ref()?.plugins.iter().find(|p| p.id == "voice") }
    fn writable(&self) -> bool { self.ready && !self.busy && self.error.is_none() && self.record.is_none() && self.fresh.is_some_and(|at| at.elapsed().as_secs() < 30) && self.calendar().is_some() }
}
fn wall() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }
fn load(j: &Journal) -> Result<Option<Record>, String> {
    let r = j.load()?;
    if let Some(r) = &r {
        let id = request_id(&r.request)?; let p = &r.request["payload"];
    if !matches!(p["id"].as_str(),Some("calendar" | "voice")) || !p["enabled"].is_boolean() || p != &json!({"id":p["id"],"enabled":p["enabled"]}) || !r.request["previousEnabled"].is_boolean()
            || r.receipt.as_ref().is_some_and(|v| v["id"] != id || !matches!(v["state"].as_str(), Some("succeeded" | "unknown")) || v["updatedAt"].as_u64().is_none()) { return Err("Invalid retained plugin setting; changes remain guarded".into()); }
    }
    Ok(r)
}
fn acknowledge(r: &Record, data: &Inventory) -> Result<Value, String> {
    let p = data.plugins.iter().find(|p| Some(p.id.as_str()) == r.request["payload"]["id"].as_str()).ok_or("Plugin response omitted requested setting")?;
    if Some(p.enabled) != r.request["payload"]["enabled"].as_bool() { return Err("Requested enabled state is not observed; result remains uncertain".into()); }
    // This acknowledges an observed setting, not runtime collection/report work.
    Ok(json!({"id":request_id(&r.request)?,"state":"succeeded","updatedAt":wall()}))
}
fn read(port: u16, j: &Journal, remote: bool) -> Result<Outcome, String> {
    let record = load(j)?;
    let pending = record.as_ref().is_some_and(|r| !r.receipt.as_ref().is_some_and(|v| v["state"] == "succeeded"));
    let data = if remote || pending { Some(client::get(port, "/api/plugins?v=2").and_then(decode)?) } else { None };
    if let (Some(r), Some(data)) = (&record, &data) { if pending { if let Ok(receipt) = acknowledge(r, data) { j.receipt(request_id(&r.request)?, receipt)?; } } }
    Ok(Outcome { data, record: load(j)? })
}
pub fn refresh(s: &mut State) {
    if s.demo || s.plugins.busy { return; }
    s.plugins.busy = true;
    let j = s.plugins.journal.clone(); s.plugins.worker.request((s.port, j), |(port, j)| read(port, &j, true));
}
pub fn open(s: &mut State, tx: &mut Tx) {
    crate::retention::close(s, tx);
    s.plugins.calendar_view.visible = false;
    crate::reading::leave(s, tx); s.schedules.visible = false; s.proposals.visible = false; s.plugins.visible = true;
    refresh(s); tx.focus("plugins-refresh", true);
}
fn begin(s: &mut State) {
    if s.demo || !s.plugins.writable() { return; }
    s.plugins.review = s.plugins.calendar().map(|p| !p.enabled);
}
fn submit(s: &mut State) {
    if s.demo || !s.plugins.writable() { return; }
    let Some(enabled) = s.plugins.review else { return; };
    let previous = s.plugins.calendar().unwrap().enabled;
    change(s, "calendar", previous, enabled);
}
fn change(s: &mut State, id: &'static str, previous: bool, enabled: bool) {
    if s.demo || !s.plugins.writable() { return; }
    if previous == enabled { s.plugins.error = Some("Setting changed during review. Close this review and refresh before changing it.".into()); return; }
    let request = json!({"requestId":uuid::Uuid::new_v4().to_string(),"previousEnabled":previous,"payload":{"id":id,"enabled":enabled}});
    let j = s.plugins.journal.clone(); s.plugins.busy = true;
    s.plugins.worker.request((s.port, j, request), |(port, j, request)| {
        let current = client::get(port, "/api/plugins?v=2").and_then(decode)?;
        if current.plugins.iter().find(|p| Some(p.id.as_str()) == request["payload"]["id"].as_str()).is_none_or(|p| Some(p.enabled) != request["previousEnabled"].as_bool()) { return Err("Setting changed before dispatch. Nothing was sent; refresh and review again.".into()); }
        let r = j.claim(request)?;
        let result = client::post(port, "/api/plugins?v=2", &r.request["payload"]).and_then(decode).and_then(|data| {
            j.receipt(request_id(&r.request)?, acknowledge(&r, &data)?)?; Ok(data)
        });
        let data = match result {
            Ok(data) => Some(data),
            Err(error) => { j.receipt(request_id(&r.request)?, json!({"id":request_id(&r.request)?,"state":"unknown","updatedAt":wall(),"error":format!("{error}. Setting may have changed. Refresh observes settings only; this request will never be resent automatically.")}))?; None }
        };
        Ok(Outcome { data, record: load(&j)? })
    });
}
pub fn poll(s: &mut State, now: f64) -> bool {
    if s.demo { return false; } let mut changed = false;
    if let Some(result) = s.plugins.worker.take() {
        changed = true; let w = &mut s.plugins; w.busy = false; w.ready = true; w.next_check = now + 2.0;
        match result {
            Ok(out) => { if let Some(data) = out.data { w.data = Some(data); w.fresh = Some(std::time::Instant::now()); } w.record = out.record; w.error = None; if w.record.is_some() { w.review = None; } },
            Err(e) => { if let Ok(r) = w.journal.load() { w.record = r; } w.error = Some(e); w.fresh = None; }
        }
    }
    if now >= s.plugins.next_check && !s.plugins.busy && s.plugins.review.is_none() {
        let j = s.plugins.journal.clone(); s.plugins.busy = true;
        // Discover enabled first-party navigation once via settings GET only.
        // Listing never loads the plugin runtime or starts Calendar collection.
        s.plugins.worker.request((s.port, j, s.plugins.visible || s.plugins.data.is_none()), |(port, j, visible)| read(port, &j, visible));
    }
    changed
}
fn dismiss(s: &mut State) {
    let w = &mut s.plugins; if w.busy { return; } let Some(r) = &w.record else { return; };
    if !w.dismiss_checked && !r.receipt.as_ref().is_some_and(|v| v["state"] == "succeeded") { w.dismiss_checked = true; return; }
    match request_id(&r.request).and_then(|id| w.journal.dismiss(id)) { Ok(()) => { w.record = None; w.error = None; w.dismiss_checked = false; }, Err(e) => w.error = Some(e) }
}
pub fn view(s: &State) -> El {
    view_with_motion(s, false)
}
pub fn view_with_motion(s: &State, reduced: bool) -> El {
    if s.plugins.calendar_view.visible { return crate::calendar::view_with_motion(s, reduced); }
    let w = &s.plugins; let t = s.preferences.theme();
    let mut body = col().w_full().grow(1.0).min_h(0.0).padding(24.0).gap(16.0).scroll(ScrollSpec::default())
        .child(crate::proposals::copy(s, "OPTIONAL TOOLS").color(t.subtle))
        .child(crate::proposals::copy(s, "Your workspace, extended").font(TextStyle::new(20.0, 500.0)))
        .child(crate::proposals::copy(s, "Enable the tools you want. Views and processing load only when you use them. Listing settings never runs an agent or plugin operation."));
    if let Some(e) = &w.error { body = body.child(crate::proposals::copy(s, e).key("plugins-error").role("alert").color(t.danger)); }
    if let Some(r) = &w.record {
        body = body.child(crate::proposals::copy(s, if r.receipt.as_ref().is_some_and(|v| v["state"] == "succeeded") { "Requested setting observed. This does not confirm collection or report execution." } else { "Setting change uncertain. Inspect refreshed settings and other clients before releasing the guard. No automatic resend." }).key("plugin-operation-status").role("status"))
            .child(button(s, "plugin-operation-dismiss", if w.dismiss_checked { "I inspected settings and other clients; release local guard" } else { "Dismiss retained setting result…" }, |s, _| dismiss(s)).disabled(w.busy))
            .child(crate::proposals::copy(s, serde_json::to_string_pretty(r).unwrap_or_default()).key("plugin-operation-context"));
        if w.dismiss_checked { body = body.child(crate::proposals::copy(s, "Releasing this local guard does not undo the setting, stop work, delete reports or prove that the request was not received.").role("alert")); }
    }
    if let Some(enabled) = w.review {
        body = body.child(crate::proposals::copy(s, if enabled { "Enable Calendar? This permits activity and Git evidence processing when Calendar is used. No agent or model call is required." } else { "Disable Calendar? This stops its collection and disposes its loaded runtime. Saved reports are retained; standalone WeekTrace CLI and agent instructions are unchanged." }).key("plugin-setting-warning").role("alert"))
            .child(button(s, "plugin-setting-confirm", if enabled { "Confirm enable Calendar" } else { "Confirm disable Calendar" }, |s, _| submit(s)).disabled(!w.writable()))
            .child(button(s, "plugin-setting-cancel", "Close review without changing settings", |s, _| s.plugins.review = None).disabled(w.busy));
    }
    let mut card = col().key("plugin-calendar-card").w_full().padding(20.0).gap(12.0).radius(12.0).border(1.0, t.rule)
        .child(crate::proposals::copy(s, "Calendar · First-party · v1").font(TextStyle::new(16.0, 500.0)))
        .child(crate::proposals::copy(s, "Explore recorded agent activity with the WeekTrace engine. No agent or model call is required."))
        .child(crate::proposals::copy(s, "Access: retained activity and Git evidence · opens conversations"));
    if let Some(p) = w.calendar() {
        if p.enabled && p.available { card = card.child(button(s, "plugin-calendar-open", "Open Calendar", crate::calendar::open)); }
        card = card.child(crate::proposals::copy(s, format!("{} · {}\nTimezone: {}", if p.enabled { "Enabled" } else { "Disabled" }, if p.available { "Available" } else { "Unavailable" }, p.timezone)).key("plugin-calendar-state"))
            .child(button(s, "plugin-calendar-toggle", if p.enabled { "Review disabling Calendar…" } else { "Review enabling Calendar…" }, |s, _| begin(s)).checked(p.enabled).disabled(!w.writable() || w.review.is_some()));
        if let Some(reason) = &p.reason { card = card.child(crate::proposals::copy(s, reason).key("plugin-calendar-reason").role("status"))
            .child(button(s, "plugin-calendar-setup", "Open WeekTrace setup in browser", |s, tx| {
                if let Err(error) = tx.open_url_then("https://github.com/minollisantiago/WeekTrace", |s: &mut State, result, _| {
                    if let Err(error) = result { s.plugins.error = Some(format!("Could not open setup link: {error}")); }
                }) { s.plugins.error = Some(format!("Could not open setup link: {error}")); }
            })); }
    } else { card = card.child(crate::proposals::copy(s, "Calendar settings unavailable. Refresh to load supported plugin metadata.").key("plugin-calendar-unavailable").role("status")); }
    body = body.child(card).child(crate::proposals::copy(s, "Disabling stops collection; saved reports are retained. Agents can continue using the WeekTrace CLI, instructions and standalone reports."))
        .child(crate::proposals::copy(s, "Trusted first-party plugins only. This host does not install or sandbox third-party code."));
    if let Some(p) = w.voice() {
        let mut card = col().key("plugin-voice-card").w_full().padding(20.0).gap(12.0).radius(12.0).border(1.0,t.rule)
            .child(crate::proposals::copy(s,"Voice Assistant · First-party · v1").font(TextStyle::new(16.0,500.0)))
            .child(crate::proposals::copy(s,"Use your ChatGPT subscription to direct work by voice. Select Voice Assistant on the left rail or press Ctrl+Shift+Space to start or end a call."))
            .child(button(s,"plugin-voice-toggle",if p.enabled {"Disable Voice Assistant"} else {"Enable Voice Assistant"},|s,_| {
                if let Some(enabled) = s.plugins.voice().map(|p| p.enabled) { change(s,"voice",enabled,!enabled); }
            }).checked(p.enabled).disabled(!w.writable() || w.review.is_some()));
        if let Some(reason) = &p.reason { card = card.child(crate::proposals::copy(s,reason)); }
        for (key, heading, detail) in [
            ("voice-projects", "Projects", "List projects, create a new project or link an existing folder. Kimaki creates a Discord channel for each new project."),
            ("voice-threads", "Threads", "Start a thread or send a follow-up. Sending interrupts a running agent. Say “queue” to wait until it finishes."),
            ("voice-updates", "Updates", "Find a thread, check what’s running or hear the latest agent report."),
            ("voice-read-aloud", "Read aloud", "Ask “Read the last three messages in this thread.” Say “Continue reading” for longer messages."),
            ("voice-limits", "Limits", "Voice uses your projects directory (~/projects by default). Use the project browser for other locations or to choose a Discord server. Handle permission requests, attachments and slash commands in chat."),
            ("voice-example", "Try saying", "“Create a project called Orchard and start building a landing page.”"),
        ] {
            card = card.child(col().key(key).w_full().gap(4.0)
                .child(crate::proposals::copy(s, heading).font(TextStyle::new(13.0, 500.0)))
                .child(crate::proposals::copy(s, detail).color(t.subtle)));
        }
        card = card.child(crate::proposals::copy(s,"During a call, OpenAI receives microphone audio and relevant workspace context. Clear requests take effect immediately. Ending the call doesn’t stop accepted work."));
        body = body.child(card);
    }
    col().key("plugins-workspace").grow(1.0).min_w(0.0).h_full().fill(t.surface).radius(14.0).border(1.0, t.rule)
        .child(row().w_full().padding(16.0).gap(8.0).wrap().child(crate::proposals::copy(s, "Workspace · Plugins").font(TextStyle::new(16.0, 500.0)).grow(1.0))
            .child(button(s, "plugins-refresh", "Refresh plugin settings", |s, _| refresh(s)).disabled(w.busy))
            .child(button(s, "plugins-close", "Return to conversation", |s, tx| { s.plugins.visible = false; crate::reading::restore(s, tx); })))
        .child(body)
}

#[cfg(test)] mod tests {
    use super::*;
    fn fixture() -> Value { json!({"plugins":[{"id":"calendar","enabled":false,"available":false,"reason":"WeekTrace not installed","timezone":"America/Bogota"}]}) }
    #[test] fn preserves_availability_and_rejects_unsupported_duplicate_or_invalid_metadata() {
        let p = decode(fixture()).unwrap().plugins.remove(0); assert!(!p.available); assert_eq!(p.reason.as_deref(), Some("WeekTrace not installed")); assert_eq!(p.timezone, "America/Bogota");
        let mut v = fixture(); v["plugins"][0]["id"] = "third-party".into(); assert!(decode(v).is_err());
        let mut v = fixture(); let p = v["plugins"][0].clone(); v["plugins"].as_array_mut().unwrap().push(p); assert!(decode(v).is_err());
        let mut v = fixture(); v["plugins"][0]["enabled"] = "true".into(); assert!(decode(v).is_err());
    }
    #[test] fn acknowledgement_means_exact_observed_setting_not_plugin_execution() {
        let r = Record { request: json!({"requestId":uuid::Uuid::new_v4().to_string(),"previousEnabled":true,"payload":{"id":"calendar","enabled":false}}), receipt: None };
        assert_eq!(acknowledge(&r, &decode(fixture()).unwrap()).unwrap()["state"], "succeeded");
        let mut v = fixture(); v["plugins"][0]["enabled"] = true.into(); assert!(acknowledge(&r, &decode(v).unwrap()).is_err());
        assert!(acknowledge(&r, &decode(json!({"plugins":[]})).unwrap()).is_err());
    }
    #[test] fn native_plugin_card_preserves_reason_and_report_retention_in_both_themes() {
        for light in [false, true] {
            let mut settings = fixture();
            settings["plugins"].as_array_mut().unwrap().push(json!({"id":"voice","enabled":false,"available":true,"reason":null,"timezone":"UTC"}));
            let mut s = crate::initial(); s.demo = true; s.plugins.visible = true; s.plugins.data = Some(decode(settings).unwrap());
            if light { s.preferences.mode = crate::appearance::Mode::Light; }
            let mut rt = rune::Runtime::new(s, |s, _| view(s), (1080.0, 800.0), rune::Env::new(!light, 1.0));
            for _ in 0..3 { rt.frame(0.016); }
            for key in ["plugins-workspace", "plugin-calendar-state", "plugin-calendar-reason", "plugin-calendar-toggle", "plugin-voice-toggle", "voice-projects", "voice-threads", "voice-updates", "voice-limits", "voice-example"] { assert!(rt.find(key).is_some(), "missing {key}"); }
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
}
