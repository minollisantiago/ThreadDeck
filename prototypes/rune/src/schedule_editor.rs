//! Native schedule forms. Emit only editable changed fields, never advanced settings.
use crate::{State, schedules::Schedule, session_controls::button};
use rune::{El, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use serde_json::{Value, json};

const PRESETS: [(&str, &str, &str); 3] = [
    ("weekly", "Mondays · 12:00 UTC", "0 12 * * 1"),
    ("daily", "Every day · 12:00 UTC", "0 12 * * *"),
    ("weekdays", "Weekdays · 12:00 UTC", "0 12 * * 1-5"),
];
fn preset(s: &mut State, expression: &str) {
    if let Some(editor) = &mut s.schedules.editor {
        if !editor.submitted && editor.original.is_none() && !s.schedules.ops.busy {
            editor.expression = TextEdit::new(expression);
        }
    }
}

pub struct Editor {
    pub original: Option<Schedule>, pub project: String, pub name: TextEdit, pub prompt: TextEdit,
    pub expression: TextEdit, pub agent: TextEdit, pub model: TextEdit, pub overlap: bool,
    pub discard: bool, pub error: Option<String>, pub submitted: bool, pub operation_id: Option<String>,
}
impl Editor {
    fn new(project: String, original: Option<Schedule>) -> Self {
        let task = original.as_ref();
        Self { project, name: TextEdit::new(task.and_then(|t| t.name.clone()).unwrap_or_default()), prompt: TextEdit::new(task.and_then(|t| t.prompt.clone()).unwrap_or_default()),
            expression: TextEdit::new(task.map_or("0 12 * * 1", |t| t.expression.as_str())), agent: TextEdit::new(task.and_then(|t| t.agent.clone()).unwrap_or_default()), model: TextEdit::new(task.and_then(|t| t.model.clone()).unwrap_or_default()), overlap: task.is_some_and(|t| t.allow_concurrency), original, discard: false, error: None, submitted: false, operation_id: None }
    }
    fn request(&self, names: bool) -> Result<Value, String> {
        let prompt = &self.prompt.text; let expression = self.expression.text.trim(); let name = self.name.text.trim();
        if prompt.trim().is_empty() || prompt.encode_utf16().count() > 128 * 1024 { return Err("Enter an instruction of at most 128 Ki UTF-16 code units".into()); }
        if expression.is_empty() || expression.encode_utf16().count() > 200 { return Err("Enter cron or a future UTC ISO timestamp ending in Z (at most 200 characters)".into()); }
        if names && (name.encode_utf16().count() > 100 || name.chars().any(|c| c.is_control())) { return Err("Use a single-line schedule name of at most 100 characters".into()); }
        let agent = self.agent.text.trim(); let model = self.model.text.trim();
        if agent.encode_utf16().count() > 200 || model.encode_utf16().count() > 300 { return Err("Agent or model is too long".into()); }
        if !model.is_empty() && !model.split_once('/').is_some_and(|(provider, model)| !provider.is_empty() && !provider.chars().any(char::is_whitespace) && !model.is_empty()) { return Err("Use provider/model".into()); }
        let request = if let Some(original) = &self.original {
            let mut changes = serde_json::Map::new();
            if names && name != original.name.as_deref().unwrap_or("") { changes.insert("name".into(), name.into()); }
            if prompt != original.prompt.as_deref().unwrap_or("") { changes.insert("prompt".into(), prompt.clone().into()); }
            // Compare the literal expression before trimming, as Electron does.
            // No sendAt key means the existing timezone survives unchanged.
            if self.expression.text != original.expression { changes.insert("sendAt".into(), expression.into()); }
            if agent != original.agent.as_deref().unwrap_or("") { changes.insert("agent".into(), agent.into()); }
            if model != original.model.as_deref().unwrap_or("") { changes.insert("model".into(), model.into()); }
            if self.overlap != original.allow_concurrency { changes.insert("allowConcurrency".into(), self.overlap.into()); }
            if changes.is_empty() { return Err("No changes to save".into()); }
            json!({"action":"edit","id":original.id,"revision":original.revision,"changes":changes})
        } else {
            if !crate::identity::valid_id(&self.project) { return Err("Select a registered project".into()); }
            let mut request = json!({"action":"create","projectId":self.project,"prompt":prompt,"sendAt":expression,"agent":agent,"model":model,"allowConcurrency":self.overlap});
            if names && !name.is_empty() { request["name"] = name.into(); } request
        };
        if serde_json::to_vec(&request).map_err(|e| e.to_string())?.len() > 250 * 1024 { return Err("Encoded request exceeds the backend limit".into()); } Ok(request)
    }
}
fn names(s: &State) -> bool { s.controls.supports("schedule-names-v1") && s.schedules.data.as_ref().is_some_and(|d| d.names_supported) }
pub fn create(s: &mut State, tx: &mut Tx) {
    if !crate::schedules::writable(s) || s.schedules.ops.locked() { return; }
    let id = s.projects.get(s.project).filter(|p| crate::identity::valid_id(&p.id)).or_else(|| s.projects.iter().find(|p| crate::identity::valid_id(&p.id))).map(|p| p.id.clone()).unwrap_or_default();
    create_for(s, &id, tx);
}
pub(super) fn create_for(s: &mut State, project: &str, tx: &mut Tx) {
    if !crate::schedules::writable(s) || s.schedules.ops.locked() || !s.projects.iter().any(|p| p.id == project && crate::identity::valid_id(&p.id)) { return; }
    s.schedules.editor = Some(Editor::new(project.into(), None)); tx.focus("schedule-edit-prompt", true);
}
pub fn edit(s: &mut State, tx: &mut Tx) {
    if !crate::schedules::writable(s) || s.schedules.ops.locked() { return; }
    let Some(task) = s.schedules.data.as_ref().and_then(|d| d.schedules.iter().find(|t| Some(t.id) == s.schedules.selected)).filter(|t| t.editable && t.prompt.is_some()).cloned() else { return; };
    s.schedules.editor = Some(Editor::new(task.project_id.clone(), Some(task))); tx.focus("schedule-edit-prompt", true);
}
pub fn restore_failed(s: &mut State, tx: &mut Tx) {
    if s.schedules.ops.busy || s.schedules.editor.is_some() || !s.schedules.ops.receipt.as_ref().is_some_and(|r| r.state == "failed") { return; }
    let Some(record) = &s.schedules.ops.record else { return; }; let request = record.request.clone();
    let action = request["action"].as_str().unwrap_or("");
    let (mut editor, fields) = if action == "create" {
        (Editor::new(request["projectId"].as_str().unwrap_or("").into(), None), request.clone())
    } else if action == "edit" {
        let Some(mut original) = s.schedules.data.as_ref().and_then(|d| d.schedules.iter().find(|t| Some(t.id) == request["id"].as_u64())).cloned() else { s.schedules.ops.error = Some("Original schedule is no longer in inventory. Retained fields remain visible; nothing was discarded.".into()); return; };
        // Never silently rebase an old failed edit onto another revision.
        original.revision = request["revision"].as_str().unwrap_or("").into();
        (Editor::new(original.project_id.clone(), Some(original)), request["changes"].clone())
    } else { return; };
    for (key, field) in [("name", &mut editor.name), ("prompt", &mut editor.prompt), ("sendAt", &mut editor.expression), ("agent", &mut editor.agent), ("model", &mut editor.model)] { if let Some(value) = fields[key].as_str() { *field = TextEdit::new(value); } }
    if let Some(overlap) = fields["allowConcurrency"].as_bool() { editor.overlap = overlap; }
    let Some(id) = request["requestId"].as_str() else { return; };
    if let Err(e) = s.schedules.ops.journal.dismiss(id) { s.schedules.ops.error = Some(e); return; }
    s.schedules.ops.record = None; s.schedules.ops.receipt = None; s.schedules.ops.error = None;
    s.schedules.editor = Some(editor); tx.focus("schedule-edit-prompt", true);
}
fn close(s: &mut State) {
    if s.schedules.ops.busy { return; }
    if let Some(e) = &mut s.schedules.editor {
        let durable = e.submitted && e.operation_id.as_deref().is_some_and(|id| s.schedules.ops.record.as_ref().is_some_and(|r| r.request["requestId"].as_str() == Some(id)));
        if e.discard || durable { s.schedules.editor = None; } else { e.discard = true; }
    }
}
pub fn can_close(s: &mut State, tx: &mut Tx) -> bool {
    let Some(editor) = &mut s.schedules.editor else { return true; };
    let durable = editor.submitted && editor.operation_id.as_deref().is_some_and(|id| s.schedules.ops.record.as_ref().is_some_and(|r| r.request["requestId"].as_str() == Some(id)));
    if durable { return true; }
    s.schedules.visible = true;
    s.plugins.visible = false;
    editor.error = Some("Close/discard this editor explicitly before closing the window. Fields are retained here. If submission started, check its durable operation status before trying again.".into());
    tx.focus("schedule-editor-close", true); false
}
fn save(s: &mut State) {
    if s.schedules.ops.locked() || !crate::schedules::writable(s) { return; }
    let Some(editor) = &s.schedules.editor else { return; }; if editor.submitted { return; }
    let result = editor.request(names(s)).and_then(|request| {
        if let Some(original) = &editor.original {
            if s.schedules.data.as_ref().and_then(|d| d.schedules.iter().find(|t| t.id == original.id)).is_none_or(|t| t.revision != original.revision) { return Err("Revision conflict: schedule changed or was removed. Inputs are retained. Close and reopen from refreshed inventory before editing again.".into()); }
        } else if !s.projects.iter().any(|p| p.id == editor.project) { return Err("Project is no longer registered; refresh projects".into()); }
        Ok(request)
    });
    match result {
        Ok(request) => { s.schedules.editor.as_mut().unwrap().submitted = true; crate::schedule_operations::submit(s, request); }
        Err(error) => s.schedules.editor.as_mut().unwrap().error = Some(error),
    }
}
fn copy(s: &State, value: impl Into<String>) -> El { text(value.into()).font(TextStyle::new(12.0, 400.0).lh(21.0)).color(s.preferences.theme().text).w_full().wrap() }
fn field(s: &State, key: &str, label: &str, get: fn(&mut Editor) -> &mut TextEdit, value: &TextEdit, multiline: bool, disabled: bool) -> El {
    let t = s.preferences.theme();
    let input = text_input(value, TextStyle::new(12.0, 400.0).lh(21.0)).key(key).label(label).w_full().h(if multiline { 150.0 } else { 36.0 }).padding(8.0).fill(t.row).radius(6.0).color(t.text).focus_ring(2.0, 2.0, t.ink).disabled(disabled)
        .on_edit(move |s: &mut State| get(s.schedules.editor.as_mut().unwrap()));
    col().w_full().gap(4.0).child(copy(s, label)).child(if multiline { input } else { input.single_line() })
}
pub fn modal(s: &State,viewport:(f32,f32)) -> El {
    let t = s.preferences.theme();
    if let Some(editor) = &s.schedules.editor {
        let busy = s.schedules.ops.busy; let disabled = busy || editor.submitted;
        let mut body = col().w_full().gap(12.0).child(copy(s, if editor.original.is_some() { "Edit schedule" } else { "New project schedule" }).font(TextStyle::new(18.0, 500.0)))
            .child(row().gap(8.0).child(button(s, "schedule-editor-close", if editor.discard { "Confirm discard" } else { "Close editor" }, |s, _| close(s)).disabled(busy))
                .child(button(s, "schedule-editor-save", "Save schedule (do not run)", |s, _| save(s)).disabled(disabled || s.schedules.ops.locked() || !crate::schedules::writable(s))));
        if editor.original.is_none() {
            body = body.child(copy(s, "Choose a registered project")); let mut projects = row().w_full().gap(6.0).wrap();
            for project in s.projects.iter().filter(|p| crate::identity::valid_id(&p.id)) { let id = project.id.clone(); projects = projects.child(button(s, &format!("schedule-project-{id}"), &project.name, move |s, _| { if let Some(e) = &mut s.schedules.editor { e.project = id.clone(); } }).checked(editor.project == project.id).disabled(disabled)); } body = body.child(projects);
        } else { body = body.child(copy(s, format!("Project {} · advanced settings and destination preserved", editor.project))); }
        if names(s) { body = body.child(field(s, "schedule-edit-name", "Schedule name (optional)", |e| &mut e.name, &editor.name, false, disabled)); }
        else { body = body.child(copy(s, "Schedule names are unsupported by this bridge; name changes are omitted.")); }
        body = body.child(field(s, "schedule-edit-prompt", "Instruction (required)", |e| &mut e.prompt, &editor.prompt, true, disabled));
        if editor.original.is_none() {
            let mut presets = row().w_full().gap(6.0).wrap();
            for (key, label, expression) in PRESETS {
                presets = presets.child(button(s, &format!("schedule-preset-{key}"), label, move |s, _| preset(s, expression)).checked(editor.expression.text == expression).disabled(disabled));
            }
            body = body.child(copy(s, "Schedule presets · or enter a custom expression below")).child(presets);
        }
        body = body.child(field(s, "schedule-edit-expression", "Schedule · cron or future UTC ISO timestamp ending in Z", |e| &mut e.expression, &editor.expression, false, disabled))
            .child(copy(s, format!("Current timezone: {}. Unchanged expression preserves it; changing the expression resets it to UTC. Validated by Kimaki.", editor.original.as_ref().map_or("UTC", |t| t.timezone.as_str()))))
            .child(field(s, "schedule-edit-agent", "Agent (blank = default)", |e| &mut e.agent, &editor.agent, false, disabled))
            .child(field(s, "schedule-edit-model", "Model (provider/model, blank = default)", |e| &mut e.model, &editor.model, false, disabled))
            .child(button(s, "schedule-edit-overlap", if editor.overlap { "Allow concurrent sessions" } else { "Do not overlap (cron skips; one-time waits)" }, |s, _| { if let Some(e) = &mut s.schedules.editor { e.overlap = !e.overlap; } }).checked(editor.overlap).disabled(disabled))
            .child(copy(s, "Saving never runs the task or its existing pre-run command. New schedules create project conversations. Existing thread/notification targets and advanced options are not rewritten."));
        if let Some(error) = &editor.error { body = body.child(copy(s, error.clone()).key("schedule-editor-error").role("alert").color(t.danger)); }
        if editor.submitted { body = body.child(copy(s, "This form was submitted once. Close to check the durable operation result; this form cannot submit again.").role("status")); }
        if editor.discard { body = body.child(copy(s, "Discard unsaved schedule changes? Nothing already dispatched will be cancelled.").role("alert"))
            .child(button(s, "schedule-editor-keep", "Keep editing", |s, _| { if let Some(e) = &mut s.schedules.editor { e.discard = false; } })); }
        return dialog(s, "schedule-editor-dialog", "Schedule editor", body,viewport, |s, _| close(s));
    }
    if let Some((action, task)) = &s.schedules.confirmation {
        let run = action == "run"; let busy = s.schedules.ops.busy;
        let mut body = col().w_full().gap(14.0).child(copy(s, if run{"Run this schedule now?"}else{"Delete this schedule?"}).font(TextStyle::new(18.0, 500.0)))
            .child(copy(s,task.title()).font(TextStyle::new(14.0,600.0)))
            .child(copy(s, if run { if task.kind == "at" { "Consumes the one-time occurrence (a pre-run skip can also remove it). Dispatch does not mean the AI turn finished." } else { "Dispatches an occurrence and advances its next planned time. Dispatch does not mean the AI turn finished." } } else { "Permanently removes the routine. Does not stop an AI session or shell command already underway." }));
        if run { if let Some(command) = &task.pre_run { body = body.child(copy(s, format!("WARNING: this existing shell command will execute on the Kimaki machine too:\n{command}")).key("schedule-run-shell-warning").role("alert").color(t.danger)); } }
        body = body.child(row().w_full().justify_end().gap(8.0).flex_wrap().pt(10.0).child(crate::dialogs::action(s, "schedule-confirm-cancel", "Cancel",false,false, |s, _| s.schedules.confirmation = None).disabled(busy))
            .child(crate::dialogs::action(s, "schedule-confirm-submit", if run { "Run now" } else { "Delete schedule" },true,!run, |s, _| {
                let Some((action, task)) = &s.schedules.confirmation else { return; };
                let request = json!({"action":action,"id":task.id,"revision":task.revision});
                crate::schedule_operations::submit(s, request); s.schedules.confirmation = None;
            }).disabled(busy || s.schedules.ops.locked() || !crate::schedules::writable(s))));
        return dialog(s, "schedule-action-dialog", "Confirm schedule action", body,viewport, |s, _| { if !s.schedules.ops.busy { s.schedules.confirmation = None; } });
    }
    el()
}
fn dialog(s: &State, key: &str, label: &str, body: El,viewport:(f32,f32), close: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    crate::dialogs::overlay(key,label,"schedules-refresh",close)
        .child(crate::dialogs::scroll_body(crate::dialogs::frame(s,&format!("{key}-panel"),if key=="schedule-action-dialog"{560.0}else{700.0}).padding(24.0).child(body),(viewport.1-32.0).min(800.0)))
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn edit_emits_only_changed_fields_and_preserves_timezone_and_advanced_options() {
        let task: Schedule = serde_json::from_value(json!({"id":1,"projectId":"1580548865910898688","name":"Name","status":"planned","kind":"cron","expression":"0 12 * * 1","timezone":"America/Bogota","nextRunAt":"later","prompt":"Original","preview":"preview","threadId":"1580548865910898689","notifyOnly":true,"agent":null,"model":null,"preRun":"shell-command","allowConcurrency":false,"lastError":null,"revision":"a".repeat(64),"editable":true})).unwrap();
        let mut e = Editor::new(task.project_id.clone(), Some(task)); e.prompt = TextEdit::new("Changed café");
        let value = e.request(true).unwrap(); assert_eq!(value["changes"], json!({"prompt":"Changed café"})); assert_eq!(value["revision"], "a".repeat(64));
        e.expression = TextEdit::new("2027-01-15T09:00:00Z"); assert_eq!(e.request(true).unwrap()["changes"]["sendAt"], "2027-01-15T09:00:00Z");
        e.name = TextEdit::new("Unsupported rename"); assert!(e.request(false).unwrap()["changes"].get("name").is_none());
    }
    #[test] fn creation_never_emits_run_or_advanced_fields_and_validates_inputs() {
        let mut e = Editor::new("1580548865910898688".into(), None); assert!(e.request(true).is_err());
        e.prompt = TextEdit::new("Synthetic saved instruction"); e.name = TextEdit::new("Named");
        let v = e.request(false).unwrap(); assert_eq!(v["action"], "create"); for key in ["name", "threadId", "notifyOnly", "preRun"] { assert!(v.get(key).is_none()); }
        e.model = TextEdit::new("invalid-model"); assert!(e.request(true).is_err());
    }
    #[test] fn presets_only_change_unsubmitted_creation_expression() {
        let mut s = crate::initial();
        let mut editor = Editor::new("1580548865910898688".into(), None);
        editor.prompt = TextEdit::new("Keep instruction"); s.schedules.editor = Some(editor);
        for (_, _, expression) in PRESETS {
            preset(&mut s, expression);
            let request = s.schedules.editor.as_ref().unwrap().request(false).unwrap();
            assert_eq!(request["sendAt"], expression); assert_eq!(request["prompt"], "Keep instruction");
        }
        s.schedules.editor.as_mut().unwrap().submitted = true;
        preset(&mut s, "changed"); assert_eq!(s.schedules.editor.as_ref().unwrap().expression.text, PRESETS[2].2);
        assert!(s.schedules.ops.record.is_none()); assert!(s.composer.outgoing.is_empty());
    }
}
