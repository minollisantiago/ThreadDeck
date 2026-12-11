//! Capability-gated session controls over the existing client bridge.
use crate::{State, client};
use rune::{El, Latest, TextStyle, Tx, col, el, row, text};
use serde::Deserialize;
use std::time::Duration;

#[derive(Deserialize)] pub struct Info { protocol: u32, actor: String, pub capabilities: Vec<String> }
pub struct Controls {
    pub info_worker: Latest<Result<Info, String>>, pub abort_worker: Latest<(String, Result<bool, String>)>,
    pub info: Option<Info>, pub error: Option<String>, pub status: Option<String>,
    loading: bool, next_info: f64, pub stop_thread: Option<String>, pub stopping: bool,
}
impl Controls {
    pub fn new() -> Self { Self { info_worker: Latest::default(), abort_worker: Latest::default(), info: None, error: None, status: None, loading: false, next_info: 0.0, stop_thread: None, stopping: false } }
    pub fn supports(&self, capability: &str) -> bool { self.info.as_ref().is_some_and(|info| info.capabilities.iter().any(|value| value == capability)) }
}
pub fn refresh(s: &mut State) {
    if s.demo || s.controls.loading { return; } s.controls.loading = true;
    s.controls.info_worker.request(s.port, |port| client::get(port, "/api/chat/info").and_then(|value| serde_json::from_value::<Info>(value).map_err(|e| e.to_string()))
        .and_then(|info| if info.protocol == 1 && info.actor == "local-operator" { Ok(info) } else { Err("Incompatible local client bridge".into()) }));
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if s.demo { return false; } let mut changed = false;
    if let Some(result) = s.controls.info_worker.take() {
        s.controls.loading = false; s.controls.next_info = now + 30.0; changed = true;
        match result { Ok(info) => { s.controls.info = Some(info); s.controls.error = None; }, Err(error) => { s.controls.info = None; s.controls.error = Some(error); } }
    }
    if let Some((thread, result)) = s.controls.abort_worker.take() {
        s.controls.stopping = false; changed = true;
        if s.thread.as_deref() == Some(&thread) {
            match result { Ok(true) => s.controls.status = Some("Current turn stopped; queued prompts cleared.".into()), Ok(false) => s.controls.status = Some("No active turn was stopped.".into()),
                Err(error) => s.controls.status = Some(format!("Stop could not be confirmed: {error}. Refresh status before trying again.")) }
        }
        crate::refresh(s);
    }
    if !s.controls.loading && now >= s.controls.next_info { refresh(s); }
    if !s.controls.loading { tx.wake_after(Duration::from_secs_f64((s.controls.next_info - now).max(0.01))); }
    changed
}
pub fn request_stop(s: &mut State, tx: &mut Tx) {
    if s.controls.supports("abort") && !s.controls.stopping && crate::chat_header::working(s) {
        s.controls.stop_thread = s.thread.clone(); tx.focus("cancel-stop", true);
    }
}
fn confirm_stop(s: &mut State) {
    if !s.controls.supports("abort") || s.controls.stopping { return; }
    let Some(thread) = s.controls.stop_thread.take().filter(|id| crate::identity::valid_id(id) && s.thread.as_ref() == Some(id)) else { return; };
    s.controls.stopping = true; s.controls.status = Some("Stopping current turn…".into());
    s.controls.abort_worker.request((s.port, thread), |(port, thread)| {
        let result = client::post(port, &format!("/api/chat/threads/{thread}/abort"), &serde_json::json!({}))
            .and_then(|value| value["stopped"].as_bool().ok_or_else(|| "Invalid stop acknowledgement".into())); (thread, result)
    });
}
pub fn button(s: &State, key: &str, label: &str, action: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme(); el().key(key).role("button").label(label).help(label).focusable(true).min_h(32.0).px(10.0).radius(8.0).center().hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
        .child(text(label).font(TextStyle::new(11.0, 400.0)).color(t.ink)).on_press(action)
}
pub fn stop_button(s: &State) -> El {
    if !s.controls.supports("abort") || !crate::chat_header::working(s) { return el(); }
    button(s, "stop-turn", if s.controls.stopping { "Stopping…" } else { "Stop" }, request_stop).disabled(s.controls.stopping)
}
pub fn connection(s: &State) -> El {
    if s.demo || s.controls.supports("prompt") { return el(); } let t = s.preferences.theme();
    row().key("bridge-connection").w_full().gap(12.0).center_y()
        .child(text(s.controls.error.as_deref().unwrap_or(if s.controls.info.is_some() { "This local bridge does not support prompt submission." } else { "Connecting to the local client bridge…" })).role("status").font(TextStyle::new(11.0, 400.0)).color(t.danger).grow(1.0).min_w(0.0).wrap())
        .child(button(s, "reconnect-bridge", "Reconnect", |s, _| refresh(s)).disabled(s.controls.loading))
}
pub fn modal(s: &State) -> El {
    if s.controls.stop_thread.is_none() { return el(); } let t = s.preferences.theme();
    el().key("stop-confirmation").role("dialog").label("Stop the current turn?").absolute(0.0, 0.0).w_full().h_full().padding(28.0).center().fill(crate::appearance::hex("#000000").alpha(0.65))
        .focus_return("stop-turn").modal_tx(true, |s: &mut State, _: &mut Tx| s.controls.stop_thread = None)
        .child(col().w_full().max_w(460.0).padding(24.0).gap(18.0).radius(14.0).fill(t.surface).border(1.0, t.rule)
            .child(text("Stop the current turn?").font(TextStyle::new(16.0, 500.0)).color(t.text))
            .child(text("This also clears queued prompts for this thread. Your unsent draft is kept.").font(TextStyle::new(12.0, 400.0).lh(22.2)).color(t.muted).w_full().wrap())
            .child(row().gap(12.0).child(button(s, "cancel-stop", "Cancel", |s, _| s.controls.stop_thread = None))
                .child(button(s, "confirm-stop", "Stop and clear queue", |s, _| confirm_stop(s)))) )
}
