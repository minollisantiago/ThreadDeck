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
    if clean && (s.composer.uploading || s.composer.drafts.values().any(|draft| !draft.files.is_empty()) || s.composer.outgoing.iter().any(|item| !item.files.is_empty())) {
        s.upload_storage.confirm = false;
        s.upload_storage.error = Some("Finish or remove native draft attachments and reconcile attachment deliveries before cleaning storage. Native drafts are kept locally, so cleanup is blocked rather than assuming backend protection.".into());
        return;
    }
    let storage = &mut s.upload_storage;
    if s.demo || storage.busy || (clean && (!storage.confirm || storage.uncertain || storage.usage.is_none())) { return; }
    storage.busy = true; storage.confirm = false; storage.error = None; storage.status = None;
    storage.worker.request((s.port, clean), |(port, clean)| {
        if clean && let Err(error) = check_local_references(&crate::appearance::state_directory()) { return (false, Err(error)); }
        let response = if clean { client::post(port, "/api/chat/storage/clean", &serde_json::json!({})) }
            else { client::get(port, "/api/chat/storage") };
        (clean, response.and_then(parse))
    });
}
// Check unloaded drafts and delivery journals too, including another window's
// saved work. Fail closed on unreadable records. New uploads are covered by the
// backend's one-hour grace; no UI can race a new upload into eligibility.
fn check_local_references(root: &std::path::Path) -> Result<(), String> {
    use std::{fs, io::Read};
    for (directory, drafts) in [("drafts", true), ("operations", false)] {
        let entries = match fs::read_dir(root.join(directory)) { Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue, Err(e) => return Err(format!("Cannot verify native attachment references: {e}")) };
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().is_none_or(|extension| extension != "json") { continue; }
            let mut bytes = Vec::new(); fs::File::open(path).map_err(|e| e.to_string())?.take(1024 * 1024 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            if bytes.len() > 1024 * 1024 { return Err("Native attachment reference record exceeds the safety limit".into()); }
            let files = if drafts { serde_json::from_slice::<crate::draft_store::Record>(&bytes).map_err(|e| e.to_string())?.data.files }
                else { serde_json::from_slice::<crate::composer::Outgoing>(&bytes).map_err(|e| e.to_string())?.files };
            if !files.is_empty() { return Err("Cleanup blocked: saved native drafts or delivery journals contain attachments. Send/remove draft attachments and reconcile pending deliveries first.".into()); }
        }
    }
    Ok(())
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
        .child(text("Unused uploads expire after 10 days. Cleanup keeps a one-hour safety grace period. Backend-protected drafts, submitted attachments and legacy files are kept. Cleanup is blocked while native drafts or delivery journals contain attachments, including saved drafts in other windows.").font(font).color(t.muted).w_full().wrap());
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
    #[test] fn saved_unloaded_drafts_block_cleanup_and_corrupt_records_fail_closed() {
        let root = std::env::temp_dir().join(format!("rune-storage-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("drafts")).unwrap(); let path = root.join("drafts/1580548865910898688.json");
        assert!(check_local_references(&root).is_ok());
        let mut record = crate::draft_store::Record::default(); record.data.files.push(crate::composer::File { id: uuid::Uuid::new_v4().to_string(), name: "kept.txt".into(), available: false });
        std::fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap(); assert!(check_local_references(&root).is_err());
        std::fs::write(&path, b"broken").unwrap(); assert!(check_local_references(&root).is_err());
        std::fs::remove_file(path).unwrap(); std::fs::remove_dir(root.join("drafts")).unwrap(); std::fs::remove_dir(root).unwrap();
    }
}
