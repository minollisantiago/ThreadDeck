//! Backend-owned upload accounting and explicit cleanup. Never delete local
//! attachment paths or retry an uncertain cleanup request automatically.
use crate::{State, client, session_controls::button};
use rune::{El, Latest, TextStyle, Tx, col, row, text};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Usage { used: u64, reclaimable: u64, protected: u64, count: u64, budget: u64 }
fn parse(value: serde_json::Value) -> Result<Usage, String> {
    let usage: Usage = serde_json::from_value(value).map_err(|e| format!("Invalid storage response: {e}"))?;
    if usage.budget == 0 || usage.reclaimable > usage.used || usage.protected > usage.used {
        return Err("Invalid upload storage totals".into());
    }
    Ok(usage)
}
#[derive(Default)]
pub struct Storage {
    pub worker: Latest<(bool, Result<Usage, String>)>, usage: Option<Usage>,
    busy: bool, confirm: bool, uncertain: bool, error: Option<String>, status: Option<String>,
}
pub fn open(s: &mut State, tx: &mut Tx) {
    if s.demo { return; }
    s.shell.popup = Some(crate::shell::Popup::Storage); s.upload_storage.confirm = false;
    load(s, false); tx.focus("popup-close", true);
}
fn load(s: &mut State, clean: bool) {
    if clean && (s.composer.uploading || !crate::draft_store::flush(s)) {
        s.upload_storage.confirm = false;
        s.upload_storage.error = Some("Finish uploading and resolve native draft conflicts/storage errors before cleaning. Cleanup was not requested.".into());
        return;
    }
    let storage = &mut s.upload_storage;
    if s.demo || storage.busy || (clean && (!storage.confirm || storage.uncertain || storage.usage.is_none())) { return; }
    storage.busy = true; storage.confirm = false; storage.error = None; storage.status = None;
    storage.worker.request((s.port, clean), |(port, clean)| {
        if clean && let Err(error) = crate::upload_refs::synchronize(&crate::appearance::state_directory(), port) { return (false, Err(format!("Cleanup blocked: attachment protection was not acknowledged. {error}"))); }
        let response = if clean { client::post(port, "/api/chat/storage/clean", &serde_json::json!({})) }
            else { client::get(port, "/api/chat/storage") };
        (clean, response.and_then(parse))
    });
}
pub fn poll(s: &mut State) -> bool {
    let Some((clean, result)) = s.upload_storage.worker.take() else { return false; };
    let storage = &mut s.upload_storage; storage.busy = false;
    match result {
        Ok(usage) => { storage.usage = Some(usage); storage.uncertain = false;
            storage.status = Some(if clean { "Cleanup acknowledged. Protected uploads were kept." } else { "Storage usage refreshed." }.into()); }
        Err(error) => { storage.usage = None; storage.uncertain |= clean;
            storage.error = Some(if storage.uncertain { format!("Cleanup outcome could not be confirmed. Refresh usage before another explicit cleanup; no automatic retry will run. {error}") }
                else { format!("Upload storage unavailable: {error}") }); }
    }
    true
}
fn size(bytes: u64) -> String { format!("{:.1} MiB", bytes as f64 / 1024.0 / 1024.0) }
pub fn view(s: &State) -> El {
    let t = s.preferences.theme(); let storage = &s.upload_storage; let font = TextStyle::new(12.0, 400.0).lh(20.0);
    let mut body = col().key("upload-storage-panel").w_full().gap(12.0)
        .child(text("Unused uploads expire after 10 days. Cleanup keeps a one-hour safety grace period. Native drafts and delivery journals are registered with backend protection before cleanup, including unloaded saved drafts. Cleanup is blocked if protection cannot be confirmed.").font(font).color(t.muted).w_full().wrap());
    if let Some(usage) = &storage.usage {
        body = body.child(text(format!("{} / {} · {} files\n{} unreferenced · {} protected", size(usage.used), size(usage.budget), usage.count, size(usage.reclaimable), size(usage.protected)))
            .key("upload-storage-usage").font(font).color(t.text).w_full().wrap());
    }
    if let Some(error) = &storage.error { body = body.child(text(error).key("upload-storage-error").role("alert").font(font).color(t.danger).w_full().wrap()); }
    if storage.busy { body = body.child(text("Updating upload storage…").role("status").font(font).color(t.muted)); }
    if let Some(status) = &storage.status { body = body.child(text(status).key("upload-storage-status").role("status").font(font).color(t.muted).w_full().wrap()); }
    body = body.child(button(s, "upload-storage-refresh", "Refresh usage", |s, _| load(s, false)).disabled(storage.busy));
    if storage.confirm {
        body = body.child(text("Permanently remove eligible unused uploads? This cannot be undone.").font(font).color(t.text).w_full().wrap())
            .child(row().gap(8.0)
                .child(button(s, "upload-storage-cancel", "Cancel cleanup", |s, _| s.upload_storage.confirm = false))
                .child(button(s, "upload-storage-confirm", "Confirm cleanup", |s, _| load(s, true))));
    } else {
        body = body.child(button(s, "upload-storage-clean", "Clean unused files", |s, tx| { s.upload_storage.confirm = true; tx.focus("upload-storage-cancel", true); })
            .disabled(storage.busy || storage.uncertain || storage.usage.is_none()));
    }
    body
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn accounting_requires_complete_nonnegative_integer_totals() {
        let valid = serde_json::json!({"used":200,"reclaimable":100,"protected":100,"count":2,"budget":1024});
        assert_eq!(parse(valid.clone()).unwrap().count, 2);
        for (key, bad) in [("used", serde_json::json!(-1)), ("count", serde_json::json!(1.5)), ("budget", serde_json::json!(0)), ("protected", serde_json::json!(201))] {
            let mut value = valid.clone(); value[key] = bad; assert!(parse(value).is_err());
        }
        assert!(parse(serde_json::json!({"used":0})).is_err());
    }
}
