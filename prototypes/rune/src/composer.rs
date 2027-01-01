//! Submission is one-shot; receipt checks never repeat the POST.
use crate::{State, client};
use rune::{Latest, TextEdit, Tx};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, io::Write, path::PathBuf, time::Duration};

fn available() -> bool { true }
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub id: String, pub name: String, #[serde(default = "available")] pub available: bool,
    #[serde(default, skip_serializing_if="Option::is_none")] pub size: Option<u64>,
    #[serde(default, rename = "audioPrompt", skip_serializing_if = "std::ops::Not::not")] pub audio_prompt: bool,
}
impl File {
    pub fn submission(&self) -> Value {
        let mut value = json!({"id":self.id,"name":self.name});
        if self.audio_prompt { value["audioPrompt"] = json!(true); }
        value
    }
}
fn uploaded_audio_intent(file: &mut File, existing: &[File], capable: bool) {
    // Explicit forward/record intent survives capability loss while bytes upload.
    // Submission will refuse it, not silently turn it into a plain attachment.
    file.audio_prompt |= capable && crate::audio_prompt::supported(&file.name) && !existing.iter().any(|file| file.audio_prompt);
}
#[derive(Default)]
pub struct Draft {
    pub text: TextEdit, pub files: Vec<File>, pub starting: crate::model_picker::Starting,
    pub before_screen: Option<String>,
}
enum Upload { Path(PathBuf), Image(rune::ClipboardImage), PublishedAudio { path: String, name: String } }
#[derive(Clone, Serialize, Deserialize)]
pub struct Outgoing {
    // `thread` is the legacy journal field name: numeric thread ID, or a
    // namespaced project draft key. Never send this field directly as threadId.
    pub id: String, pub thread: String, pub text: String, pub files: Vec<File>, pub delivery: String,
    pub state: String, pub error: Option<String>,
    #[serde(default)] pub message_ids: Vec<String>,
    #[serde(default)] pub created_thread: Option<String>,
    #[serde(default)] pub created_session: Option<String>,
}
impl Outgoing {
    pub fn terminal(&self) -> bool { matches!(self.state.as_str(), "submitted" | "failed") }
}
#[derive(Deserialize)]
struct Receipt {
    id: String, state: String,
    #[serde(rename = "messageIds")] message_ids: Vec<String>,
    error: Option<String>,
    #[serde(rename = "threadId")] thread_id: Option<String>,
    #[serde(rename = "sessionId")] session_id: Option<String>,
}
pub struct Composer {
    pub editor_layout:crate::editor_presentation::Layout,
    pub vim_editor: Option<(String, crate::vim_editor::Editor)>,
    pub recording: crate::audio_recording::Recorder,
    pub screen: crate::screen_prompt::Session,
    pub focused: bool,
    pub expanded: bool, pub editor_anchor: Option<(String, f32)>, pub editor_away: bool,
    pub editor_prefix: Option<std::time::Instant>,
    pub drafts: HashMap<String, Draft>, pub outgoing: Vec<Outgoing>, pub error: Option<String>,
    pub worker: Latest<(String, Result<Value, String>)>,
    pub uploads: Latest<(String, Vec<Result<(File, Option<Vec<u8>>), String>>)>,
    pub pills: crate::attachments::Pills,
    pub uploading: bool, busy: bool, next_check: f64, next_operation: usize,
    pub dragging: bool,
    journal: PathBuf,
    journal_error: bool,
}
impl Composer {
    #[cfg(test)]
    pub(crate) fn test_journal(&mut self) -> &mut PathBuf { &mut self.journal }
    pub fn acknowledge_creation(&mut self, id: &str) {
        if let Err(error) = std::fs::remove_file(self.journal.join(format!("{id}.json"))) { self.error = Some(format!("Conversation created; delivery journal cleanup failed: {error}")); }
        if let Some(item) = self.outgoing.iter_mut().find(|o| o.id == id) { if let Some(thread) = &item.created_thread { item.thread = thread.clone(); } }
    }
    pub fn new(demo: bool) -> Self {
        let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            .or_else(|| std::env::var_os("XDG_STATE_HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
        let journal = root.join("ThreadDeckRunePrototype/operations");
        let mut outgoing = Vec::new();
        let mut error = None;
        if !demo && journal.exists() {
            match std::fs::read_dir(&journal) {
                Ok(entries) => for entry in entries {
                    let result = entry.map_err(|e| e.to_string()).and_then(|entry| {
                        if entry.path().extension().is_none_or(|e| e != "json") { return Ok(None); }
                        let bytes = std::fs::read(entry.path()).map_err(|e| e.to_string())?;
                             let mut item: Outgoing = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                             for file in &mut item.files { file.available = false; }
                        if uuid::Uuid::parse_str(&item.id).is_err() { return Err("Invalid delivery journal ID".into()); }
                        item.state = "unknown".into();
                        item.error = Some("Recovered after restart; checking delivery, never resending automatically.".into());
                        Ok(Some(item))
                    });
                    match result { Ok(Some(item)) => outgoing.push(item), Ok(None) => {}, Err(e) => error = Some(e) }
                },
                Err(e) => error = Some(e.to_string()),
            }
        }
        let journal_error = error.is_some();
        Self { editor_layout:Default::default(),vim_editor: None, recording: Default::default(), screen: Default::default(), focused: false, expanded: false, editor_anchor: None, editor_away: false, editor_prefix: None,
            drafts: HashMap::new(), outgoing, error, worker: Latest::default(), uploads: Latest::default(), pills: Default::default(), journal_error,
            uploading: false, dragging: false, busy: false, next_check: 0.0, next_operation: 0, journal }
    }
    pub fn blocked(&self, thread: &str) -> bool {
        self.screen.blocks(thread) || self.journal_error || self.busy || self.uploading || self.recording.blocks(thread) || self.recording.uploading || self.outgoing.iter().any(|o| o.thread == thread && !o.terminal())
    }
    pub fn upload_journal_blocked(&self) -> bool { self.journal_error || self.busy }
    fn record(&self, item: &Outgoing) -> Result<(), String> {
        std::fs::create_dir_all(&self.journal).map_err(|e| e.to_string())?;
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&self.journal, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        }
        let mut options = std::fs::OpenOptions::new(); options.write(true).create_new(true);
        #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
        let mut file = options.open(self.journal.join(format!("{}.json", item.id))).map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec(item).map_err(|e| e.to_string())?).and_then(|_| file.sync_all()).map_err(|e| e.to_string())
    }
    pub fn poll(&mut self, port: u16, now: f64, demo: bool, audio_capable: bool, tx: &mut Tx) -> bool {
        if !self.expanded {
            for draft in self.drafts.values_mut().filter(|d|d.text.has_replacements()) {draft.text.clear_replacements();}
        }
        let mut changed = false;
        if let Some((thread, results)) = self.uploads.take() {
            self.uploading = false;
            let draft = self.drafts.entry(thread).or_default();
            for result in results {
                // Uploading alone never transcribes or dispatches. Match Electron's
                // first-audio default only when the published capability is present.
                match result { Ok((mut file, preview)) => {
                    if let Some(bytes) = preview { self.pills.load(&file.id, bytes); }
                    uploaded_audio_intent(&mut file, &draft.files, audio_capable);
                    draft.files.push(file);
                }, Err(e) => self.error = Some(e) }
            }
            changed = true;
        }
        if let Some((id, result)) = self.worker.take() {
            self.busy = false;
            self.next_check = now + 2.0;
            if let Some(item) = self.outgoing.iter_mut().find(|o| o.id == id) {
                let result = result.and_then(|value| serde_json::from_value::<Receipt>(value).map_err(|e| e.to_string()))
                    .and_then(|r| if r.id == id && ["accepted", "creating", "publishing", "published", "transcribing", "dispatching", "submitted", "failed", "unknown"].contains(&r.state.as_str()) { Ok(r) } else { Err("Unexpected delivery receipt".into()) });
                match result {
                    Ok(receipt) => {
                        if item.thread.starts_with("project:") && receipt.state == "submitted" && (receipt.thread_id.as_deref().is_none_or(|id| !crate::identity::valid_id(id)) || receipt.session_id.as_deref().is_none_or(|id| id.is_empty())) {
                            item.state = "unknown".into(); item.error = Some("Creation receipt is missing a valid thread/session identity; checking read-only, never resending.".into());
                        } else { item.state = receipt.state; item.error = receipt.error; item.message_ids = receipt.message_ids; item.created_thread = receipt.thread_id; item.created_session = receipt.session_id; }
                    }
                    Err(error) => { item.state = "unknown".into(); item.error = Some(format!("Delivery uncertain: {error}. Do not resend; checking receipt.")); }
                }
                if item.terminal() && !demo && !item.thread.starts_with("project:") {
                    if let Err(e) = std::fs::remove_file(self.journal.join(format!("{id}.json"))) {
                        self.error = Some(format!("Delivery resolved but journal cleanup failed: {e}"));
                    }
                }
            }
            changed = true;
        }
        if !demo && !self.busy && now >= self.next_check {
            let count = self.outgoing.len();
            if let Some(index) = (0..count).map(|i| (i + self.next_operation) % count).find(|i| !self.outgoing[*i].terminal()) {
                self.next_operation = index + 1;
                let id = self.outgoing[index].id.clone();
                self.busy = true;
                self.worker.request((port, id), |(port, id)| {
                    let result = client::get(port, &format!("/api/chat/operations/{id}")); (id, result)
                });
            }
        }
        if self.outgoing.iter().any(|o| !o.terminal()) && !self.busy && !demo {
            tx.wake_after(Duration::from_secs_f64((self.next_check - now).max(0.01)));
        }
        changed
    }
}

pub fn send(s: &mut State, tx: &mut Tx, delivery: &str) {
    if s.demo || s.replay_mode { return; }
    if !s.controls.supports("prompt") { s.composer.error = Some("The local client bridge is unavailable. Reconnect before sending.".into()); return; }
    if delivery == "queue" && !s.controls.supports("queue") { s.composer.error = Some("This bridge does not support queued prompts.".into()); return; }
    if s.composer_stale() { s.composer.error = Some("Backend data is unavailable or stale. Reconnect before sending.".into()); return; }
    let Some(thread) = s.draft_key().cloned() else { return; };
    if let Some(project) = thread.strip_prefix("project:") {
        if !s.projects.iter().any(|p| p.id == project && crate::identity::valid_id(&p.id)) { s.composer.error = Some("Reconnect to a registered project before creating a conversation.".into()); return; }
    }
    if s.composer.busy || s.composer.blocked(&thread) { return; }
    if let Some(problem) = s.draft_store.problem(&thread) { s.composer.error = Some(problem); return; }
    let audio_capable = s.controls.supports("audio-prompt");
    let draft = s.composer.drafts.entry(thread.clone()).or_default();
    if let Some(problem) = crate::audio_prompt::problem(&draft.text.text, &draft.files, audio_capable) { s.composer.error = Some(problem); return; }
    if draft.files.iter().any(|file| !file.available) { s.composer.error = Some("Reattach restored files before sending.".into()); return; }
    if draft.text.text.encode_utf16().count() > 50_000 || (draft.text.text.trim().is_empty() && draft.files.is_empty()) {
        s.composer.error = Some("Enter a message or attach files; limit 50,000 characters.".into()); return;
    }
    let invocation = crate::command_picker::parse(&draft.text.text, &s.commands.entries);
    if thread.starts_with("project:") && draft.text.text.trim_start().starts_with('/') && !s.controls.supports("initial-invocation") { s.composer.error = Some("Update the bridge to start a conversation with a command or skill.".into()); return; }
    if draft.text.text.trim_start().starts_with('/') && (!s.commands.loaded || s.commands.error.is_some()) {
        s.composer.error = Some(s.commands.error.clone().unwrap_or_else(|| "Wait for the command catalog before invoking a command or skill.".into())); return;
    }
    if let Some((entry, arguments)) = &invocation {
        if thread.starts_with("project:") && entry.kind == "control" && !crate::command_picker::model_control(&entry.name) { s.composer.error = Some("Session controls require an existing conversation.".into()); return; }
        if entry.kind == "control" && entry.name == "rename" {
            if delivery == "queue" || !draft.files.is_empty() { s.composer.error = Some("Rename requires Send now and no attachments.".into()); return; }
            crate::rename::open_invocation(s, arguments); return;
        }
        if entry.kind == "skill" && delivery == "queue" { s.composer.error = Some("Skills cannot be queued. Choose Send now.".into()); return; }
        if entry.kind == "control" && crate::command_picker::model_control(&entry.name) {
            if delivery == "queue" || !draft.files.is_empty() { s.composer.error = Some("Model controls require Send now and no attachments.".into()); return; }
            crate::model_picker::open_invocation(s, &entry.name, arguments); return;
        }
    }
    let starting = draft.starting.clone();
    if thread.starts_with("project:") && !matches!(starting, crate::model_picker::Starting::Inherit) && !s.controls.supports("initial-model") {
        s.composer.error = Some("Update the bridge to use the starting model saved in this draft.".into()); return;
    }
    if crate::screen_prompt::prepare(s,tx,&thread,delivery) {return;}
    let draft = &s.composer.drafts[&thread];
    let item = Outgoing { id: uuid::Uuid::new_v4().to_string(), thread: thread.clone(), text: draft.text.text.clone(),
        files: draft.files.clone(), delivery: delivery.into(), state: "pending".into(), error: None, message_ids: vec![], created_thread: None, created_session: None };
    if let Err(e) = s.composer.record(&item) {
        s.composer.error = Some(format!("Not sent: cannot save delivery journal: {e}")); return;
    }
    if let Err(error) = s.draft_store.consume(&thread) {
        if std::fs::remove_file(s.composer.journal.join(format!("{}.json", item.id))).is_err() { s.composer.journal_error = true; }
        s.composer.error = Some(error); return;
    }
    s.upload_refs.refresh();
    let mut body = json!({ "requestId": item.id, "kind": "prompt", "text": item.text,
        "delivery": delivery, "files": item.files.iter().map(File::submission).collect::<Vec<_>>() });
    set_target(&mut body, &thread);
    if thread.starts_with("project:") { starting.submit(&mut body); }
    if let Some((entry, arguments)) = invocation { body["kind"] = json!(entry.kind); body["name"] = json!(entry.name); body["text"] = json!(arguments); }
    s.composer.drafts.insert(thread, Draft::default());
    s.composer.error = None;
    s.composer.busy = true;
    let id = item.id.clone(); s.composer.outgoing.push(item);
    crate::compose_ui::jump_latest(s, tx);
    s.composer.worker.request((s.port, id, body), |(port, id, body)| {
        (id, client::post(port, "/api/chat/submit", &body))
    });
}

fn set_target(body: &mut Value, key: &str) {
    if let Some(project) = key.strip_prefix("project:") { body["projectId"] = json!(project); }
    else { body["threadId"] = json!(key); }
}

/// Session controls share the one-shot journal/receipt machinery but never
/// consume the editor draft or dispatch as an ordinary agent prompt.
pub fn control(s: &mut State, name: &str, arguments: &str, consume: Option<&str>) -> Option<String> {
    if s.demo || s.replay_mode || s.transcript_stale || !s.controls.supports("model-controls") || name != "models" { return None; }
    let thread = s.thread.clone()?;
    if s.composer.blocked(&thread) || s.draft_store.problem(&thread).is_some() { return None; }
    let item = Outgoing { id: uuid::Uuid::new_v4().to_string(), thread: thread.clone(), text: format!("/{name} {arguments}"), files: vec![], delivery: "send".into(), state: "pending".into(), error: None, message_ids: vec![], created_thread: None, created_session: None };
    if let Err(error) = s.composer.record(&item) { s.composer.error = Some(format!("Control not sent: cannot save delivery journal: {error}")); return None; }
    if consume.is_some_and(|expected| s.composer.drafts.get(&thread).is_some_and(|draft| draft.text.text == expected && draft.files.is_empty())) {
        if let Err(error) = s.draft_store.consume(&thread) {
            if std::fs::remove_file(s.composer.journal.join(format!("{}.json", item.id))).is_err() { s.composer.journal_error = true; }
            s.composer.error = Some(error); return None;
        }
        s.composer.drafts.insert(thread.clone(), Draft::default());
    }
    let id = item.id.clone(); let body = json!({"requestId":id,"threadId":thread,"kind":"control","name":name,"text":arguments,"delivery":"send","files":[]});
    s.composer.outgoing.push(item); s.composer.busy = true; s.composer.error = None;
    s.composer.worker.request((s.port, id.clone(), body), |(port, id, body)| (id, client::post(port, "/api/chat/submit", &body)));
    Some(id)
}

pub fn attach(s: &mut State, tx: &mut Tx) {
    if crate::audio_recording::capturing(s) { s.composer.recording.attachment_blocked = true; return; }
    if s.demo || s.replay_mode || s.composer.uploading || s.composer.journal_error { return; }
    if !s.controls.supports("files") { s.composer.error = Some("The bridge does not support file attachments.".into()); return; }
    let Some(thread) = s.draft_key().cloned() else { return; };
    let options = rune::FileDialogOptions { title: "Attach up to 10 files · 10 MiB each".into(), add_to_recent: false, ..Default::default() };
    tx.open_files(options, move |s: &mut State, result, _| {
        match result {
            Ok(Some(paths)) => {
                stage(s, &thread, paths.into_iter().map(Upload::Path).collect());
            }
            Ok(None) => {}, Err(e) => s.composer.error = Some(e.to_string()),
        }
    });
}

pub fn can_attach(s: &State) -> bool {
    !s.demo && !s.replay_mode && !s.composer.recording.pending() && s.controls.supports("files") && !s.composer_stale() && !s.composer.uploading && !s.composer.journal_error
        && s.draft_key().is_some_and(|thread| !s.composer.screen.blocks(thread) && s.draft_store.problem(thread).is_none() && s.composer.drafts.get(thread).is_none_or(|draft| draft.files.len() < 10))
}
pub fn can_forward_audio(s: &State, message: &str, file: &client::Attachment) -> bool {
    can_attach(s) && s.controls.supports("audio-prompt")
        && crate::audio_prompt::supported(&file.filename)
        && crate::audio_playback::mime(&file.filename, file.content_type.as_deref()).is_some()
        && file.size <= 10 * 1024 * 1024
        && s.draft_key().is_some_and(|key| s.thread.as_deref() == Some(key.as_str()) && !s.composer.blocked(key)
            && !s.composer.drafts.get(key).is_some_and(|draft| draft.files.iter().any(|file| file.audio_prompt)))
        && [s.thread.as_deref().unwrap_or(""), message, file.id.as_str()].iter().all(|id| crate::identity::valid_id(id))
}
/// Forwarding stages a newly acknowledged upload with explicit durable intent;
/// it never reuses a published Discord ID as an upload ID and never sends.
pub fn forward_audio(s: &mut State, message: &str, file: &client::Attachment) {
    if !can_forward_audio(s, message, file) { s.composer.error = Some("Reconnect, resolve draft/delivery errors and remove the existing audio prompt before forwarding. Audio must be a supported file up to 10 MiB.".into()); return; }
    let Some(thread) = s.thread.clone() else { return; };
    let path = format!("/api/chat/threads/{thread}/messages/{message}/attachments/{}", file.id);
    stage(s, &thread, vec![Upload::PublishedAudio { path, name: file.filename.clone() }]);
}
fn stage(s: &mut State, thread: &str, uploads: Vec<Upload>) {
    if uploads.is_empty() { return; }
    if crate::audio_recording::capturing(s) { s.composer.recording.attachment_blocked = true; return; }
    if s.composer.recording.pending() { s.composer.error = Some("Finish attaching or discard the recording before adding other files.".into()); return; }
    if s.composer.uploading { s.composer.error = Some("Files are still uploading. Try again when they finish.".into()); return; }
    if !s.controls.supports("files") || s.composer_stale() || s.draft_store.problem(thread).is_some() || s.composer.journal_error || s.demo || s.replay_mode {
        s.composer.error = Some("Reconnect and resolve draft errors before attaching files.".into()); return;
    }
    if uploads.len() + s.composer.drafts.entry(thread.into()).or_default().files.len() > 10 { s.composer.error = Some("Attach at most 10 files.".into()); return; }
    s.composer.uploading = true; s.composer.error = None;
    s.composer.uploads.request((s.port, thread.to_owned(), uploads), |(port, thread, uploads)| {
        let files = uploads.into_iter().map(|upload| {
            let explicit_audio = matches!(&upload, Upload::PublishedAudio { .. });
            let mut size = None;
            let mut preview = None;
            let value = match upload {
                Upload::PublishedAudio { path, name } => crate::attachments::download(port, &path, 10 * 1024 * 1024)
                    .and_then(|bytes| if bytes.is_empty() { Err("Published audio is empty. Download or choose another recording.".into()) }
                        else { size=Some(bytes.len() as u64);crate::upload_refs::upload(|owner| client::upload_bytes(port, &name, &bytes, owner)) }),
                Upload::Path(path) => {
                    let (name, bytes) = client::read_upload(&path)?;
                    size = Some(bytes.len() as u64);
                    let uploaded = crate::upload_refs::upload(|owner| client::upload_bytes(port, name, &bytes, owner));
                    if matches!(name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "avif") { preview = Some(bytes); }
                    uploaded
                }
                Upload::Image(image) => {
                    size = Some(image.png().len() as u64);
                    preview = Some(image.png().to_vec());
                    crate::upload_refs::upload(|owner| client::upload_bytes(port, &format!("screenshot-{}.png", uuid::Uuid::new_v4()), image.png(), owner))
                }
            };
            value.and_then(|v| { let mut file: File = serde_json::from_value(v).map_err(|e| e.to_string())?; file.audio_prompt = explicit_audio;file.size=size; Ok((file, preview)) })
        }).collect(); (thread, files)
    });
}
pub fn drop_files(s: &mut State, files: &[PathBuf], _: &mut Tx) {
    s.composer.dragging = false;
    if let Some(thread) = s.draft_key().cloned() { stage(s, &thread, files.iter().cloned().map(Upload::Path).collect()); }
}
pub fn paste_image(s: &mut State, content: &rune::ClipboardContent, _: &mut Tx) -> bool {
    let Some(image) = content.image() else { return false; };
    if let Some(thread) = s.draft_key().cloned() { stage(s, &thread, vec![Upload::Image(image.clone())]); }
    true // Image paste never inserts an accompanying clipboard caption as prompt text.
}

pub fn restore(s: &mut State, id: &str) {
    let Some(item) = s.composer.outgoing.iter().find(|o| o.id == id && o.state == "failed").cloned() else { return; };
    let draft = s.composer.drafts.entry(item.thread).or_default();
    if !draft.text.text.is_empty() || !draft.files.is_empty() { s.composer.error = Some("Clear the current draft before restoring.".into()); return; }
    draft.text = TextEdit::new(item.text); draft.files = item.files;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn explicit_forward_intent_is_not_downgraded_when_capability_disappears() {
        let mut forwarded = File { id: uuid::Uuid::new_v4().to_string(), name: "voice.wav".into(), available: true, audio_prompt: true, size:None };
        uploaded_audio_intent(&mut forwarded, &[], false); assert!(forwarded.audio_prompt);
        assert!(crate::audio_prompt::problem("", &[forwarded.clone()], false).is_some());
        let mut plain = forwarded.clone(); plain.audio_prompt = false;
        uploaded_audio_intent(&mut plain, &[forwarded], true); assert!(!plain.audio_prompt);
        uploaded_audio_intent(&mut plain, &[], false); assert!(!plain.audio_prompt);
    }
    #[test] fn project_submissions_have_exactly_one_real_target_and_old_journals_remain_readable() {
        let mut body = json!({"kind":"prompt"}); set_target(&mut body, "project:1580548865910898688");
        assert_eq!(body["projectId"], "1580548865910898688"); assert!(body.get("threadId").is_none());
        let mut body = json!({"kind":"prompt"}); set_target(&mut body, "1580548865910898689");
        assert_eq!(body["threadId"], "1580548865910898689"); assert!(body.get("projectId").is_none());
        let mut old = serde_json::to_value(item("unknown")).unwrap(); old.as_object_mut().unwrap().remove("created_thread"); old.as_object_mut().unwrap().remove("created_session");
        let loaded: Outgoing = serde_json::from_value(old).unwrap(); assert!(loaded.created_thread.is_none()); assert!(loaded.created_session.is_none());
    }
    fn item(state: &str) -> Outgoing {
        Outgoing { id: uuid::Uuid::new_v4().to_string(), thread: "1580548865910898688".into(), text: "Preserve me".into(),
            delivery: "send".into(), files: vec![], state: state.into(), error: None, message_ids: vec![], created_thread: None, created_session: None }
    }
    #[test]
    fn only_final_receipts_unlock_the_thread() {
        let mut composer = Composer::new(true);
        for state in ["pending", "accepted", "creating", "publishing", "published", "transcribing", "dispatching", "unknown", "submitted", "failed"] {
            composer.outgoing = vec![item(state)];
            assert_eq!(composer.blocked("1580548865910898688"), !composer.outgoing[0].terminal(), "{state}");
        }
    }
    #[test]
    fn malformed_journal_locks_delivery() {
        let mut composer = Composer::new(true);
        composer.journal_error = true;
        assert!(composer.blocked("any-thread"));
    }
    #[test]
    fn journal_cannot_overwrite_an_existing_intent() {
        let mut composer = Composer::new(true);
        composer.journal = std::env::temp_dir().join(format!("rune-test-{}", uuid::Uuid::new_v4()));
        let original = item("pending");
        composer.record(&original).unwrap();
        let mut changed = original.clone(); changed.text = "Must not replace".into();
        assert!(composer.record(&changed).is_err());
        let path = composer.journal.join(format!("{}.json", original.id));
        let stored: Outgoing = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(stored.text, original.text);
        std::fs::remove_file(path).unwrap(); std::fs::remove_dir(composer.journal).unwrap();
    }
    #[test]
    fn failed_restore_never_overwrites_a_draft_or_resends() {
        let mut s = crate::initial(); s.composer = Composer::new(true);
        let failed = item("failed"); let id = failed.id.clone(); let thread = failed.thread.clone();
        s.composer.outgoing.push(failed);
        s.composer.drafts.entry(thread.clone()).or_default().text = TextEdit::new("Existing draft");
        restore(&mut s, &id);
        assert_eq!(s.composer.drafts[&thread].text.text, "Existing draft");
        s.composer.drafts.insert(thread.clone(), Draft::default());
        restore(&mut s, &id);
        assert_eq!(s.composer.drafts[&thread].text.text, "Preserve me");
        assert!(!s.composer.busy);
    }
    #[test]
    fn uncertain_prompts_cannot_be_restored_as_a_new_send() {
        let mut s = crate::initial(); s.composer = Composer::new(true);
        let uncertain = item("unknown"); let id = uncertain.id.clone();
        s.composer.outgoing.push(uncertain);
        restore(&mut s, &id);
        assert!(s.composer.drafts.is_empty());
    }
}
