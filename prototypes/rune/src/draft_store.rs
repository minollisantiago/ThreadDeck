//! Private revisioned drafts. Atomic replacement plus an OS-held file lock makes
//! compare-and-swap real across client windows; no stale lock-file recovery guess.
use crate::{State, composer::{Draft, File}};
use rune::{Latest, TextEdit, Tx};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io::{Read, Write}, path::{Path, PathBuf}, time::Duration};

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Data { pub text: String, pub anchor: usize, pub head: usize, pub files: Vec<File>, #[serde(default)] pub starting: crate::model_picker::Starting }
impl Data {
    fn capture(draft: &Draft) -> Self {
        // The editable screen transcript and local-only images live in memory until Send.
        let text = draft.before_screen.as_ref().unwrap_or(&draft.text.text).clone();
        let files = draft.files.iter().filter(|f| !crate::screen_prompt::local(&f.id)).cloned().collect();
        Self { anchor: draft.text.anchor.min(text.len()), head: draft.text.focus.min(text.len()), text, files, starting: draft.starting.clone() }
    }
    fn draft(mut self, restored: bool) -> Draft {
        if restored { for file in &mut self.files { file.available = false; } }
        let mut text = TextEdit::new(self.text); text.set_selection(self.anchor, self.head); Draft { text, files: self.files, starting: self.starting, before_screen: None }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Record { pub revision: String, pub data: Data }
#[derive(Clone)]
pub enum Job { Save { base: String, data: Data, force: bool, revision: String }, Probe }
#[derive(Debug)]
pub enum Error { Conflict, Storage(String) }
impl std::fmt::Display for Error { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { match self { Self::Conflict => f.write_str("Draft changed in another window. Reload it or explicitly keep this draft."), Self::Storage(e) => write!(f, "Draft storage unavailable: {e}") } } }
fn io(error: impl ToString) -> Error { Error::Storage(error.to_string()) }
fn location(root: &Path, key: &str) -> Result<(PathBuf, String), Error> {
    let (directory, id) = if let Some(id) = key.strip_prefix("project:") { (root.with_file_name("project-drafts"), id) } else { (root.to_path_buf(), key) };
    if !crate::identity::valid_id(id) { return Err(io("Invalid draft key")); }
    Ok((directory, id.into()))
}
fn read_key(root: &Path, key: &str) -> Result<Record, Error> { let (root, id) = location(root, key)?; read(&root.join(format!("{id}.json"))) }
fn read(path: &Path) -> Result<Record, Error> {
    let file = match fs::File::open(path) { Ok(f) => f, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Record::default()), Err(e) => return Err(io(e)) };
    let mut bytes = Vec::new(); file.take(1024 * 1024 + 1).read_to_end(&mut bytes).map_err(io)?;
    if bytes.len() > 1024 * 1024 { return Err(io("Saved draft exceeds the 1 MiB safety limit")); }
    serde_json::from_slice(&bytes).map_err(io)
}
fn write(root: &Path, thread: &str, base: &str, data: &Data, force: bool, pending: Option<&str>, revision: Option<&str>) -> Result<Record, Error> {
    let (root, thread) = location(root, thread)?; let root = root.as_path();
    fs::create_dir_all(root).map_err(io)?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(root, fs::Permissions::from_mode(0o700)).map_err(io)?; }
    let mut options = fs::OpenOptions::new(); options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
    let lock = options.open(root.join(format!("{thread}.lock"))).map_err(io)?;
    lock.lock().map_err(io)?;
    let path = root.join(format!("{thread}.json")); let current = read(&path)?;
    if !force && current.revision != base && pending != Some(current.revision.as_str()) { return Err(Error::Conflict); }
    let record = Record { revision: revision.map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_owned), data: data.clone() };
    let bytes = serde_json::to_vec(&record).map_err(io)?;
    if bytes.len() > 1024 * 1024 { return Err(io("Draft exceeds the 1 MiB safety limit")); }
    let temporary = root.join(format!("{thread}.{}.tmp", record.revision));
    let mut options = fs::OpenOptions::new(); options.write(true).create_new(true);
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
    let result = (|| { let mut file = options.open(&temporary)?; file.write_all(&bytes)?; file.sync_all()?; drop(file); fs::rename(&temporary, path) })();
    if let Err(error) = result { let _ = fs::remove_file(temporary); return Err(io(error)); }
    drop(lock); Ok(record)
}
struct Entry { revision: String, saved: Data, observed: Data, at: f64, pub conflict: bool, pub error: Option<String>, force: bool, epoch: u64 }
pub struct Store {
    root: PathBuf, entries: HashMap<String, Entry>, pub worker: Latest<(String, u64, Job, Result<Record, Error>)>,
    busy: Option<String>, pending_revision: Option<String>, next_probe: f64, disabled: bool,
}
impl Store {
    pub fn protected_drafts() -> Result<Vec<String>, String> {
        let root = Self::new(false).root;
        let entries = match fs::read_dir(root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e.to_string()),
        };
        let mut ids = Vec::new();
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else { continue };
            if path.extension().is_some_and(|e| e == "json") && crate::identity::valid_id(id) {
                let record = read(&path).map_err(|e| e.to_string())?;
                if !record.data.text.is_empty() || !record.data.files.is_empty() { ids.push(id.to_owned()); }
            }
        }
        Ok(ids)
    }
    pub fn new(disabled: bool) -> Self {
        let state = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or_else(|| std::env::var_os("XDG_STATE_HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
        Self { root: state.join("ThreadDeckRunePrototype/drafts"), entries: HashMap::new(), worker: Latest::default(), busy: None, pending_revision: None, next_probe: 0.0, disabled }
    }
    pub fn load(&mut self, thread: &str) -> Draft {
        if self.disabled { return Draft::default(); }
        let (record, error) = match read_key(&self.root, thread) { Ok(record) => (record, None), Err(error) => (Record::default(), Some(error.to_string())) };
        let draft = record.data.draft(true); let data = Data::capture(&draft);
        self.entries.insert(thread.into(), Entry { revision: record.revision, saved: data.clone(), observed: data, at: 0.0, conflict: false, error, force: false, epoch: 0 });
        draft
    }
    pub fn problem(&self, thread: &str) -> Option<String> { self.entries.get(thread).and_then(|entry| if entry.conflict { Some(Error::Conflict.to_string()) } else { entry.error.clone() }) }
    pub fn loading(&self) -> bool { self.busy.is_some() }
    pub fn keep(&mut self, thread: &str) { if let Some(entry) = self.entries.get_mut(thread) { entry.force = true; entry.error = None; } }
    pub fn consume(&mut self, thread: &str) -> Result<(), String> {
        if self.disabled { return Ok(()); }
        let Some(entry) = self.entries.get_mut(thread) else { return Err("Draft has not been loaded.".into()); };
        if entry.conflict || entry.error.is_some() { return Err(self.problem(thread).unwrap_or_default()); }
        let pending = if self.busy.as_deref() == Some(thread) { self.pending_revision.as_deref() } else { None };
        match write(&self.root, thread, &entry.revision, &Data::default(), false, pending, None) {
            Ok(record) => { entry.epoch += 1; entry.revision = record.revision; entry.saved = Data::default(); entry.observed = Data::default(); Ok(()) },
            Err(error) => { entry.conflict = matches!(error, Error::Conflict); entry.error = Some(error.to_string()); Err(error.to_string()) }
        }
    }
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if s.draft_store.disabled { return false; } let mut changed = false;
    if let Some((thread, epoch, job, result)) = s.draft_store.worker.take() {
        s.draft_store.busy = None; s.draft_store.pending_revision = None; changed = true;
        if let Some(entry) = s.draft_store.entries.get_mut(&thread) {
            if epoch == entry.epoch { match result {
                Ok(record) => match job {
                    Job::Save { data, .. } => { if entry.saved.files != data.files { s.upload_refs.refresh(); } entry.revision = record.revision; entry.saved = data; entry.conflict = false; entry.error = None; entry.force = false; },
                    Job::Probe => if record.revision != entry.revision { entry.conflict = true; },
                },
                Err(error) => { entry.conflict |= matches!(error, Error::Conflict); entry.error = Some(error.to_string()); entry.force = false; }
            } }
        }
    }
    let mut save = None;
    for (thread, draft) in &s.composer.drafts {
        let Some(entry) = s.draft_store.entries.get_mut(thread) else { continue; }; let data = Data::capture(draft);
        if data != entry.observed { entry.observed = data.clone(); entry.at = now; }
        if entry.force || (data != entry.saved && !entry.conflict && entry.error.is_none()) {
            if now - entry.at >= 0.35 || entry.force { if save.is_none() { save = Some((thread.clone(), Job::Save { base: entry.revision.clone(), data, force: entry.force, revision: uuid::Uuid::new_v4().to_string() })); } }
            else { tx.wake_after(Duration::from_secs_f64((entry.at + 0.35 - now).max(0.01))); }
        }
    }
    if s.draft_store.busy.is_none() {
        if save.is_none() && now >= s.draft_store.next_probe && let Some(thread) = s.draft_key().filter(|thread| s.draft_store.entries.contains_key(*thread)) {
            save = Some((thread.clone(), Job::Probe)); s.draft_store.next_probe = now + 1.0;
        }
        if let Some((thread, job)) = save {
            s.draft_store.busy = Some(thread.clone()); let root = s.draft_store.root.clone();
            let epoch = s.draft_store.entries[&thread].epoch;
            s.draft_store.pending_revision = match &job { Job::Save { revision, .. } => Some(revision.clone()), _ => None };
            s.draft_store.worker.request((root, thread, epoch, job), |(root, thread, epoch, job)| {
                let result = match &job { Job::Save { base, data, force, revision } => write(&root, &thread, base, data, *force, None, Some(revision)), Job::Probe => read_key(&root, &thread) };
                (thread, epoch, job, result)
            });
        }
    }
    tx.wake_after(Duration::from_secs(1)); changed
}
pub fn reload(s: &mut State) { if let Some(thread) = s.draft_key().cloned() { if s.draft_store.busy.is_none() { let draft = s.draft_store.load(&thread); s.composer.drafts.insert(thread, draft); } } }
pub fn flush(s: &mut State) -> bool {
    if s.composer.recording.pending() {
        s.composer.error = Some("Recording is still local or uploading. Finish attaching or explicitly discard it in the composer before closing or cleaning storage.".into()); return false;
    }
    if s.draft_store.disabled { return true; } let mut safe = true;
    for (thread, draft) in &s.composer.drafts {
        let Some(entry) = s.draft_store.entries.get_mut(thread) else { continue; }; let data = Data::capture(draft);
        if data == entry.saved { continue; }
        let pending = if s.draft_store.busy.as_ref() == Some(thread) { s.draft_store.pending_revision.as_deref() } else { None };
        match write(&s.draft_store.root, thread, &entry.revision, &data, false, pending, None) {
            Ok(record) => { entry.epoch += 1; entry.revision = record.revision; entry.saved = data.clone(); entry.observed = data; },
            Err(error) => { safe = false; entry.conflict |= matches!(error, Error::Conflict); entry.error = Some(format!("Resolve draft storage before closing: {error}")); }
        }
    } s.upload_refs.refresh(); safe
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn audio_selection_is_revisioned_and_restored_without_claiming_payload_availability() {
        let root = std::env::temp_dir().join(format!("rune-audio-draft-{}", uuid::Uuid::new_v4()));
        let id = "1580548865910898688";
        let mut data = Data::default(); data.files.push(File { id: uuid::Uuid::new_v4().to_string(), name: "voice.ogg".into(), available: true, audio_prompt: false, size:None });
        let first = write(&root, id, "", &data, false, None, None).unwrap();
        data.files[0].audio_prompt = true;
        let second = write(&root, id, &first.revision, &data, false, None, None).unwrap();
        assert!(matches!(write(&root, id, &first.revision, &first.data, false, None, None), Err(Error::Conflict)));
        let restored = second.data.draft(true); assert!(restored.files[0].audio_prompt); assert!(!restored.files[0].available);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn project_drafts_have_independent_storage_and_the_same_revision_boundary() {
        let base = std::env::temp_dir().join(format!("rune-project-draft-{}", uuid::Uuid::new_v4())); let root = base.join("drafts"); let id = "1580548865910898688"; let key = format!("project:{id}");
        let original = Data { text: "Existing conversation draft".into(), ..Default::default() };
        write(&root, id, "", &original, false, None, None).unwrap();
        let data = Data { text: "Project draft Café".into(), anchor: 3, head: 5, files: vec![], starting: crate::model_picker::Starting::Automatic };
        let saved = write(&root, &key, "", &data, false, None, None).unwrap();
        assert_eq!(read_key(&root, &key).unwrap().data.text, data.text);
        assert!(matches!(write(&root, &key, "", &Data::default(), false, None, None), Err(Error::Conflict)));
        write(&root, &key, &saved.revision, &Data::default(), false, None, None).unwrap();
        assert_eq!(read_key(&root, id).unwrap().data.text, original.text);
        assert!(location(&root, "project:../../outside").is_err());
        for directory in ["drafts", "project-drafts"] { let path = base.join(directory); for entry in fs::read_dir(&path).unwrap() { fs::remove_file(entry.unwrap().path()).unwrap(); } fs::remove_dir(path).unwrap(); } fs::remove_dir(base).unwrap();
    }
    #[test] fn atomic_drafts_persist_unicode_selection_and_reject_other_window_revisions() {
        let root = std::env::temp_dir().join(format!("rune-draft-{}", uuid::Uuid::new_v4())); let thread = "1580548865910898688";
        let a = Data { text: "Café draft".into(), anchor: 2, head: 5, files: vec![], ..Default::default() };
        let saved = write(&root, thread, "", &a, false, None, None).unwrap(); assert_eq!(read(&root.join(format!("{thread}.json"))).unwrap().data.text, a.text);
        assert!(matches!(write(&root, thread, "", &Data::default(), false, None, None), Err(Error::Conflict)));
        assert_eq!(read(&root.join(format!("{thread}.json"))).unwrap().revision, saved.revision);
        let kept = write(&root, thread, "", &Data::default(), true, None, None).unwrap(); assert_ne!(kept.revision, saved.revision);
        for entry in fs::read_dir(&root).unwrap() { fs::remove_file(entry.unwrap().path()).unwrap(); } fs::remove_dir(root).unwrap();
    }
    #[test] fn consuming_a_draft_accepts_its_own_inflight_revision_but_rejects_late_stale_saves() {
        let root = std::env::temp_dir().join(format!("rune-draft-race-{}", uuid::Uuid::new_v4())); let thread = "1580548865910898688";
        let pending = "11111111-1111-4111-8111-111111111111";
        let data = Data { text: "Journaled prompt".into(), ..Default::default() };
        write(&root, thread, "", &data, false, None, Some(pending)).unwrap();
        write(&root, thread, "", &Data::default(), false, Some(pending), None).unwrap();
        assert!(matches!(write(&root, thread, "", &data, false, None, Some(pending)), Err(Error::Conflict)));
        assert!(read(&root.join(format!("{thread}.json"))).unwrap().data.text.is_empty());
        for entry in fs::read_dir(&root).unwrap() { fs::remove_file(entry.unwrap().path()).unwrap(); } fs::remove_dir(root).unwrap();
    }
}
