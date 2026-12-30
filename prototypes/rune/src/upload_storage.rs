//! Backend-owned upload accounting and explicit cleanup. Never delete local
//! attachment paths or retry an uncertain cleanup request automatically.
use crate::{State, client};
use rune::{El, Latest, ScrollSpec, TextStyle, Tx, col, el, row, text};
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
    inline_generation: Option<u64>,
    pub worker: Latest<(bool, Result<Usage, String>)>, usage: Option<Usage>,
    busy: bool, confirm: bool, uncertain: bool, error: Option<String>, status: Option<String>,
}
pub fn inline_open(s: &State) -> bool { s.upload_storage.inline_generation == Some(s.generation) }
pub fn inline_error(s: &State) -> Option<&str> {
    if inline_open(s) { s.upload_storage.error.as_deref() } else { None }
}
pub fn toggle_inline(s: &mut State, tx: &mut Tx) {
    if s.demo || s.draft_key().is_none() { return; }
    let opening = !inline_open(s);
    s.upload_storage.inline_generation = opening.then_some(s.generation);
    s.upload_storage.confirm = false;
    if opening { load(s, false); }
    tx.focus("composer-upload-storage", tx.focus_visible());
}
pub fn open(s: &mut State, tx: &mut Tx) {
    if s.demo { return; }
    s.upload_storage.inline_generation = None;
    s.shell.popup = Some(crate::shell::Popup::Storage); s.upload_storage.confirm = false;
    load(s, false); tx.focus("popup-close", true);
}
fn load(s: &mut State, clean: bool) {
    let storage = &s.upload_storage;
    if s.demo || storage.busy || (clean && (!storage.confirm || storage.uncertain || storage.usage.is_none())) { return; }
    if clean && !inline_open(s) && s.shell.popup != Some(crate::shell::Popup::Storage) { return; }
    if clean && (s.composer.uploading || !crate::draft_store::flush(s)) {
        s.upload_storage.confirm = false;
        s.upload_storage.error = Some("Finish uploading and resolve native draft conflicts/storage errors before cleaning. Cleanup was not requested.".into());
        return;
    }
    let storage = &mut s.upload_storage;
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
            storage.status = clean.then(|| "Cleanup acknowledged. Protected uploads were kept.".into()); }
        Err(error) => { storage.usage = None; storage.uncertain |= clean;
            storage.error = Some(if storage.uncertain { format!("Cleanup outcome could not be confirmed. Refresh usage before another explicit cleanup; no automatic retry will run. {error}") }
                else { format!("Upload storage unavailable: {error}") }); }
    }
    true
}
fn size(bytes: u64) -> String { format!("{:.1} MiB", bytes as f64 / 1024.0 / 1024.0) }
fn button(s: &State, key: &str, label: &str, disabled: bool, action: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    el().key(key).role("button").label(label).focusable(true).disabled(disabled)
        .opacity(if disabled { 0.5 } else { 1.0 }).px(8.0).py(4.0).radius(4.0).border(1.0,t.rule)
        .focus_ring(2.0,2.0,t.accent).child(text(label).font(TextStyle::new(11.0,400.0).lh(17.05)).color(t.subtle))
        .on_press(action)
}
pub fn view(s: &State) -> El {
    let t = s.preferences.theme(); let storage = &s.upload_storage; let font = TextStyle::new(11.0, 400.0).lh(17.05);
    let mut body = col().key("upload-storage-panel").role("region").label("Upload storage usage")
        .w_full().gap(8.0).px(10.0).pt(12.0).pb(8.0).radius(6.0).fill(t.row);
    if let Some(usage) = &storage.usage {
        body = body.child(text(format!("{} / {} · {} files\n{} unreferenced · {} protected", size(usage.used), size(usage.budget), usage.count, size(usage.reclaimable), size(usage.protected)))
            .key("upload-storage-usage").font(font).color(t.subtle).w_full().wrap());
    }
    body = body.child(text("Unused uploads expire after 10 days. Cleanup keeps a one-hour safety grace period. Drafts, submitted attachments, and legacy files are protected.").font(font).color(t.subtle).w_full().wrap());
    if !inline_open(s) && let Some(error) = &storage.error { body = body.child(text(error).key("upload-storage-error").role("alert").font(font).color(t.danger).w_full().wrap()); }
    if storage.busy { body = body.child(text("Updating upload storage…").role("status").font(font).color(t.muted)); }
    if let Some(status) = &storage.status {
        body = body.child(text(status).key("upload-storage-status").role("status").font(font).color(t.muted).w_full().wrap());
    }
    let mut actions = row().w_full().gap(8.0).flex_wrap();
    if storage.confirm {
        body = body.child(text("Permanently remove eligible unused uploads? This cannot be undone. Cleanup is blocked unless draft and delivery protection is acknowledged.").role("alert").font(font).color(t.text).w_full().wrap());
        actions = actions.child(button(s, "upload-storage-cancel", "Cancel cleanup", false, |s, tx| {
            s.upload_storage.confirm = false; tx.focus("upload-storage-clean", true);
        })).child(button(s, "upload-storage-confirm", "Confirm cleanup", storage.busy, |s, tx| {
            load(s, true); tx.focus(if inline_open(s) {"composer-upload-storage"} else {"popup-close"}, true);
        }));
    } else {
        let disabled = storage.busy || storage.uncertain || storage.usage.is_none();
        actions = actions.child(button(s, "upload-storage-clean", "Clean unused files", disabled, |s, tx| {
            s.upload_storage.confirm = true; tx.focus("upload-storage-cancel", true);
        })).child(button(s, "upload-storage-refresh", "Refresh usage", storage.busy, |s, _| load(s, false)));
    }
    body = body.child(actions);
    if inline_open(s) {
        col().key("upload-storage-scroll").w_full().mt(6.0).max_h((s.responsive.height * 0.3).min(260.0))
            .scroll(ScrollSpec::default()).child(body)
    } else { body }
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
