//! Backend-owned upload accounting and explicit cleanup. Never delete local
//! attachment paths or retry an uncertain cleanup request automatically.
use crate::{State, client};
use rune::{El, Latest, Shape, TextStyle, Tx, canvas, col, el, row, text};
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
pub fn refresh(s: &mut State) { load(s, false); }
pub fn summary(s: &State) -> String {
    s.upload_storage.usage.as_ref().map(|u| size(u.used)).unwrap_or_default()
}
pub fn open(s: &mut State, tx: &mut Tx) {
    s.shell.popup = Some(crate::shell::Popup::Storage); s.upload_storage.confirm = false;
    tx.focus("storage-back", tx.focus_visible());
}
pub fn back(s: &mut State, tx: &mut Tx) {
    s.upload_storage.confirm = false;
    s.shell.popup = Some(crate::shell::Popup::Interface);
    tx.focus("upload-storage-open", tx.focus_visible());
}
fn load(s: &mut State, clean: bool) {
    let storage = &s.upload_storage;
    if s.demo || storage.busy || (clean && (!storage.confirm || storage.uncertain || storage.usage.is_none())) { return; }
    if clean && s.shell.popup != Some(crate::shell::Popup::Storage) { return; }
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
fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 && bytes % (1 << 30) == 0 { return format!("{} GiB", bytes >> 30); }
    format!("{:.1} MiB", bytes as f64 / 1024.0 / 1024.0)
}
fn button(s: &State, key: &str, label: &str, disabled: bool, action: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    let danger = matches!(key, "upload-storage-clean" | "upload-storage-confirm");
    let color = if danger { t.danger } else { t.text };
    el().key(key).role("button").label(label).focusable(true).disabled(disabled)
        .opacity(if disabled { 0.5 } else { 1.0 }).px(12.0).h(36.0).center().radius(8.0)
        .border(1.0, if danger { t.danger.alpha(0.55) } else { t.rule })
        .fill(if danger { t.danger.alpha(0.12) } else { t.surface }).hover_fill(if danger { t.danger.alpha(0.2) } else { t.hover })
        .focus_ring(2.0,2.0,t.accent).child(text(label).font(TextStyle::new(12.0,500.0)).color(color))
        .on_press(action)
}
fn usage_view(s: &State, usage: &Usage) -> El {
    let t = s.preferences.theme();
    let ratio = usage.used as f64 / usage.budget as f64;
    let points = (0..=100).map(|i| {
        let angle = std::f32::consts::TAU * i as f32 / 100.0;
        [44.0 + 41.0 * angle.sin(), 44.0 - 41.0 * angle.cos()]
    }).collect::<Vec<_>>();
    let arc = Shape::new().stroke(points, 6.0, t.accent).drawn(ratio.min(1.0) as f32);
    let ring = el().size(88.0,88.0).radius(44.0).border(6.0,t.rule).center()
        .child(canvas(arc).absolute(0.0,0.0).size(88.0,88.0).a11y_hidden())
        .child(text(format!("{:.0}%",ratio*100.0)).font(TextStyle::new(18.0,550.0)).color(t.text));
    let files = if usage.count == 1 { "file" } else { "files" };
    let mut body = col().w_full().child(row().w_full().center_y().gap(22.0).pb(26.0).child(ring)
        .child(col().grow(1.0).min_w(0.0).gap(4.0)
            .child(text(size(usage.used)).key("upload-storage-usage").font(TextStyle::new(20.0,550.0)).color(t.text).wrap())
            .child(text(format!("of {} used · {} {files}",size(usage.budget),usage.count)).font(TextStyle::new(12.0,400.0)).color(t.muted).wrap())));
    for (label, bytes) in [("Protected",usage.protected),("Unused",usage.reclaimable),("Available",usage.budget.saturating_sub(usage.used))] {
        body = body.child(row().w_full().h(39.0).center_y().border_sides([0.0,0.0,1.0,0.0],t.rule)
            .child(text(label).font(TextStyle::new(12.0,400.0)).color(t.text).grow(1.0))
            .child(text(size(bytes)).font(TextStyle::new(12.0,400.0)).color(t.muted)));
    }
    body
}
pub fn view(s: &State) -> El {
    let t = s.preferences.theme(); let storage = &s.upload_storage; let font = TextStyle::new(11.0, 400.0).lh(17.05);
    let mut body = col().key("upload-storage-panel").role("region").label("Upload storage usage")
        .w_full().gap(14.0).px(18.0).pb(18.0)
        .child(el().w_full().h(29.0).border_sides([1.0,0.0,0.0,0.0],t.rule));
    if let Some(usage) = &storage.usage {
        body = body.child(usage_view(s,usage));
    }
    body = body.child(text("Unused uploads expire after 10 days. Cleanup gives files a one-hour grace period and keeps drafts, submitted attachments and legacy files.").font(font).color(t.muted).w_full().wrap());
    if let Some(error) = &storage.error { body = body.child(text(error).key("upload-storage-error").role("alert").font(font).color(t.danger).w_full().wrap()); }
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
            load(s, true); tx.focus("storage-back", true);
        }));
    } else {
        let disabled = s.demo || storage.busy || storage.uncertain || storage.usage.is_none();
        actions = actions.child(button(s, "upload-storage-clean", "Clean unused files", disabled, |s, tx| {
            s.upload_storage.confirm = true; tx.focus("upload-storage-cancel", true);
        }));
        if storage.error.is_some() { actions = actions.child(button(s, "upload-storage-refresh", "Refresh usage", storage.busy, |s, _| refresh(s))); }
    }
    body.child(actions)
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn settings_storage_back_cancels_pending_cleanup() {
        let mut state = crate::initial();
        state.demo = true;
        state.replay_mode = false;
        state.upload_storage.usage = Some(Usage { used: 142 << 20, protected: 131 << 20, reclaimable: 11 << 20, count: 476, budget: 2 << 30 });
        let mut rt = rune::Runtime::new(state, crate::ui::view, (1440.0,940.0), rune::Env::new(true,1.0));
        rt.frame(0.0);
        let click = |rt: &mut rune::Runtime<State>, key: &str| {
            let (x,y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
            rt.pointer_down(x,y); rt.pointer_up(x,y); rt.frame(0.0);
        };
        click(&mut rt, "settings-trigger");
        click(&mut rt, "upload-storage-open");
        assert!(rt.find("upload-storage-usage").is_some());
        rt.state.demo = false;
        rt.frame(0.0);
        click(&mut rt, "upload-storage-clean");
        assert!(rt.find("upload-storage-confirm").is_some());
        click(&mut rt, "storage-back");
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("upload-storage-open") && e.focused));
        click(&mut rt, "upload-storage-open");
        assert!(rt.find("upload-storage-confirm").is_none());
        assert!(!rt.state.upload_storage.busy);
    }
    #[test] fn accounting_requires_complete_nonnegative_integer_totals() {
        let valid = serde_json::json!({"used":200,"reclaimable":100,"protected":100,"count":2,"budget":1024});
        assert_eq!(parse(valid.clone()).unwrap().count, 2);
        for (key, bad) in [("used", serde_json::json!(-1)), ("count", serde_json::json!(1.5)), ("budget", serde_json::json!(0)), ("protected", serde_json::json!(201))] {
            let mut value = valid.clone(); value[key] = bad; assert!(parse(value).is_err());
        }
        assert!(parse(serde_json::json!({"used":0})).is_err());
    }
}
