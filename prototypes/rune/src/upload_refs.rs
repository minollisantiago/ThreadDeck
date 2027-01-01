//! Backend reference ownership, independent of window lifetime and heartbeat
//! leases. Uploads enter the store already protected; saved drafts and uncertain
//! delivery journals retain references even when their conversation isn't open.
use crate::{State, client, composer::Outgoing, draft_store::Record};
use rune::{Latest, Tx};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeSet, HashSet}, fs, io::{Read, Write}, path::{Path, PathBuf}, time::Duration};

#[derive(Default)]
pub struct References { pub worker: Latest<Result<(), String>>, pub error: Option<String>, busy: bool, next: f64 }
impl References { pub fn refresh(&mut self) { self.next = 0.0; } }
#[derive(Serialize, Deserialize)]
struct Guard { owner: String, id: Option<String> }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Resource { Draft(String), ProjectDraft(String), Delivery(String) }
impl Resource {
    fn key(&self) -> String { match self { Self::Draft(id) => format!("draft-{id}"), Self::ProjectDraft(id) => format!("project-draft-{id}"), Self::Delivery(id) => format!("delivery-{id}") } }
    fn path(&self, root: &Path) -> PathBuf { match self { Self::Draft(id) => root.join("drafts").join(format!("{id}.json")), Self::ProjectDraft(id) => root.join("project-drafts").join(format!("{id}.json")), Self::Delivery(id) => root.join("operations").join(format!("{id}.json")) } }
    fn valid(&self) -> bool { match self { Self::Draft(id) | Self::ProjectDraft(id) => crate::identity::valid_id(id), Self::Delivery(id) => uuid::Uuid::parse_str(id).is_ok() } }
}
fn private_dir(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| e.to_string())?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?; }
    Ok(())
}
fn file_options() -> fs::OpenOptions {
    let mut options = fs::OpenOptions::new(); options.write(true).create_new(true);
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
    options
}
fn atomic(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| { let mut file = file_options().open(&temporary)?; file.write_all(&serde_json::to_vec(value)?)?; file.sync_all()?; drop(file); fs::rename(&temporary, path) })();
    if let Err(error) = result { let _ = fs::remove_file(temporary); return Err(error.to_string()); } Ok(())
}
fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let mut bytes = vec![]; fs::File::open(path).map_err(|e| e.to_string())?.take(1024 * 1024 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() > 1024 * 1024 { return Err("Attachment reference record exceeds the safety limit".into()); }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}
fn json_files(path: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = match fs::read_dir(path) { Ok(entries) => entries, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]), Err(e) => return Err(e.to_string()) };
    entries.map(|entry| entry.map(|entry| entry.path()).map_err(|e| e.to_string())).filter(|path| path.as_ref().map_or(true, |path| path.extension().is_some_and(|e| e == "json"))).collect()
}
fn acknowledge(port: u16, owner: &str, ids: &[String]) -> Result<(), String> {
    let value = client::post_timeout(port, "/api/chat/files/drafts", &serde_json::json!({"owner":owner,"ids":ids}), Duration::from_secs(3))?;
    if value["ok"].as_bool() != Some(true) { return Err("Invalid attachment protection acknowledgement".into()); } Ok(())
}
fn ids(resource: &Resource, root: &Path) -> Result<Vec<String>, String> {
    let path = resource.path(root);
    if !path.try_exists().map_err(|e| e.to_string())? { return Ok(vec![]); }
    let files = match resource { Resource::Draft(_) | Resource::ProjectDraft(_) => read::<Record>(&path)?.data.files, Resource::Delivery(_) => read::<Outgoing>(&path)?.files };
    if files.len() > 10 || files.iter().any(|file| uuid::Uuid::parse_str(&file.id).is_err()) { return Err("Invalid saved attachment references".into()); }
    Ok(files.into_iter().map(|file| file.id).collect())
}

/// A unique durable guard is allocated BEFORE sending upload bytes. The backend
/// inserts its owner and file in one transaction. An uncertain upload is never
/// repeated or guessed to be unused; its guard remains conservatively retained.
pub fn upload(work: impl FnOnce(&str) -> Result<serde_json::Value, String>) -> Result<serde_json::Value, String> {
    upload_at(&crate::appearance::state_directory().join("upload-references/guards"), work)
}
fn upload_at(root: &Path, work: impl FnOnce(&str) -> Result<serde_json::Value, String>) -> Result<serde_json::Value, String> {
    private_dir(root)?;
    let key = uuid::Uuid::new_v4(); let path = root.join(format!("{key}.json"));
    let mut guard = Guard { owner: format!("threaddeck-rust-upload:{key}"), id: None }; atomic(&path, &guard)?;
    let value = work(&guard.owner)?;
    let id = value["id"].as_str().filter(|id| uuid::Uuid::parse_str(id).is_ok()).ok_or("Invalid uploaded file ID; its protection guard was kept")?;
    guard.id = Some(id.into()); atomic(&path, &guard)?; Ok(value)
}
pub fn removed(s: &mut State, id: &str) -> bool {
    if s.demo || crate::screen_prompt::local(id) { return true; }
    if uuid::Uuid::parse_str(id).is_err() { return false; }
    let root = crate::appearance::state_directory().join("upload-references/discarded");
    match private_dir(&root).and_then(|_| atomic(&root.join(format!("{id}.json")), &true)) {
        Ok(()) => { s.upload_refs.refresh(); true },
        Err(error) => { s.upload_refs.error = Some(format!("Could not record attachment removal: {error}. The attachment was kept.")); false }
    }
}

/// Serializes competing brokers, and uses the same per-draft lock as draft CAS.
/// Intents are durable before HTTP, so a lost acknowledgement/crash cannot orphan
/// a backend owner whose empty replacement must be reconciled later.
pub fn synchronize(root: &Path, port: u16) -> Result<(), String> {
    synchronize_with(root, |owner, ids| acknowledge(port, owner, ids))
}
fn synchronize_with(root: &Path, mut publish: impl FnMut(&str, &[String]) -> Result<(), String>) -> Result<(), String> {
    let refs = root.join("upload-references"); private_dir(&refs)?; private_dir(&refs.join("owners"))?;
    let lock = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(refs.join("sync.lock")).map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    let installation_path = refs.join("installation.json");
    let installation: String = if installation_path.try_exists().map_err(|e| e.to_string())? { read(&installation_path)? }
        else { let id = uuid::Uuid::new_v4().to_string(); atomic(&installation_path, &id)?; id };
    if uuid::Uuid::parse_str(&installation).is_err() { return Err("Invalid native attachment owner identity".into()); }
    let mut resources = BTreeSet::new();
    for directory in ["drafts", "project-drafts", "operations"] {
        for path in json_files(&root.join(directory))? {
            let key = path.file_stem().and_then(|s| s.to_str()).ok_or("Invalid reference filename")?.to_owned();
            let resource = match directory { "drafts" => Resource::Draft(key), "project-drafts" => Resource::ProjectDraft(key), _ => Resource::Delivery(key) };
            if !resource.valid() { return Err("Invalid saved draft/delivery identity".into()); } resources.insert(resource);
        }
    }
    for path in json_files(&refs.join("owners"))? {
        let resource: Resource = read(&path)?; if !resource.valid() { return Err("Invalid attachment owner intent".into()); } resources.insert(resource);
    }
    let mut protected = HashSet::new();
    for resource in resources {
        let _draft_lock = if matches!(&resource, Resource::Draft(_) | Resource::ProjectDraft(_)) {
            let path = resource.path(root); private_dir(path.parent().ok_or("Invalid draft path")?)?;
            let lock = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path.with_extension("lock")).map_err(|e| e.to_string())?;
            lock.lock().map_err(|e| e.to_string())?; Some(lock)
        } else { None };
        let ids = ids(&resource, root)?; let intent = refs.join("owners").join(format!("{}.json", resource.key()));
        if ids.is_empty() && !intent.try_exists().map_err(|e| e.to_string())? { continue; }
        atomic(&intent, &resource)?;
        publish(&format!("threaddeck-rust:{installation}:{}", resource.key()), &ids)?;
        protected.extend(ids.iter().cloned());
        if ids.is_empty() { fs::remove_file(intent).map_err(|e| e.to_string())?; }
    }
    for path in json_files(&refs.join("guards"))? {
        let guard: Guard = read(&path)?;
        let key = path.file_stem().and_then(|s| s.to_str()).ok_or("Invalid upload guard filename")?;
        if uuid::Uuid::parse_str(key).is_err() || guard.owner != format!("threaddeck-rust-upload:{key}") { return Err("Invalid upload guard identity".into()); }
        let discarded = if let Some(id) = &guard.id {
            if uuid::Uuid::parse_str(id).is_err() { return Err("Invalid guarded upload ID".into()); }
            refs.join("discarded").join(format!("{id}.json")).try_exists().map_err(|e| e.to_string())?
        } else { false };
        if guard.id.as_ref().is_some_and(|id| protected.contains(id)) || discarded {
            // Transfer only after persisted draft/journal protection is confirmed.
            publish(&guard.owner, &[])?; fs::remove_file(path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if s.demo { return false; } let refs = &mut s.upload_refs; let mut changed = false;
    if let Some(result) = refs.worker.take() { refs.busy = false; changed = true; refs.error = result.err().map(|error| format!("Attachment protection could not be confirmed: {error}. Local drafts are kept; reference synchronization will retry, never the upload or prompt.")); }
    if !refs.busy && now >= refs.next {
        refs.busy = true; refs.next = now + 30.0;
        refs.worker.request((crate::appearance::state_directory(), s.port), |(root, port)| synchronize(&root, port));
    }
    if !refs.busy { tx.wake_after(Duration::from_secs_f64((refs.next - now).max(0.01))); } changed
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn project_and_thread_drafts_never_share_backend_reference_owners() {
        let root = std::env::temp_dir().join(format!("rune-project-refs-{}", uuid::Uuid::new_v4()));
        let id = "1580548865910898688"; let file = uuid::Uuid::new_v4().to_string();
        for namespace in ["drafts", "project-drafts"] { private_dir(&root.join(namespace)).unwrap(); let mut record = Record::default(); record.data.files.push(crate::composer::File { id: file.clone(), name: "kept.txt".into(), available: false, audio_prompt: false, size:None }); atomic(&root.join(namespace).join(format!("{id}.json")), &record).unwrap(); }
        let mut owners = vec![]; synchronize_with(&root, |owner, ids| { assert_eq!(ids, &[file.clone()]); owners.push(owner.to_owned()); Ok(()) }).unwrap();
        assert_eq!(owners.len(), 2); assert_ne!(owners[0], owners[1]); assert!(owners.iter().any(|owner| owner.ends_with(&format!(":project-draft-{id}")))); cleanup(&root);
    }
    #[test] fn upload_is_never_attempted_before_a_durable_guard_and_uncertain_results_keep_it() {
        let root = std::env::temp_dir().join(format!("rune-guard-{}", uuid::Uuid::new_v4()));
        let result = upload_at(&root, |owner| {
            let guards = json_files(&root)?; assert_eq!(guards.len(), 1);
            let guard: Guard = read(&guards[0])?; assert_eq!(guard.owner, owner); assert!(guard.id.is_none());
            Err("lost upload acknowledgement".into())
        });
        assert!(result.is_err()); assert_eq!(json_files(&root).unwrap().len(), 1);
        assert!(read::<Guard>(&json_files(&root).unwrap()[0]).unwrap().id.is_none()); cleanup(&root);
    }
    #[test] fn unavailable_guard_storage_blocks_upload_bytes() {
        let root = std::env::temp_dir().join(format!("rune-guard-{}", uuid::Uuid::new_v4())); fs::write(&root, b"not a directory").unwrap();
        let mut called = false; assert!(upload_at(&root, |_| { called = true; Ok(serde_json::json!({})) }).is_err()); assert!(!called); fs::remove_file(root).unwrap();
    }
    #[test] fn unloaded_drafts_transfer_guards_and_empty_records_release_only_their_own_owner() {
        let root = std::env::temp_dir().join(format!("rune-refs-{}", uuid::Uuid::new_v4())); private_dir(&root.join("drafts")).unwrap(); private_dir(&root.join("upload-references/guards")).unwrap();
        let id = uuid::Uuid::new_v4().to_string(); let key = uuid::Uuid::new_v4().to_string(); let path = root.join("drafts/1580548865910898688.json");
        let mut record = Record::default(); record.data.files.push(crate::composer::File { id: id.clone(), name: "kept.txt".into(), available: false, audio_prompt: false, size:None }); atomic(&path, &record).unwrap();
        let guard_path = root.join(format!("upload-references/guards/{key}.json")); atomic(&guard_path, &Guard { owner: format!("threaddeck-rust-upload:{key}"), id: Some(id.clone()) }).unwrap();
        let mut calls = vec![]; synchronize_with(&root, |owner, ids| { calls.push((owner.to_owned(), ids.to_vec())); Ok(()) }).unwrap();
        assert_eq!(calls[0].1, vec![id]); assert_eq!(calls[1], (format!("threaddeck-rust-upload:{key}"), vec![])); assert!(!guard_path.exists());
        atomic(&path, &Record::default()).unwrap(); calls.clear(); synchronize_with(&root, |owner, ids| { calls.push((owner.to_owned(), ids.to_vec())); Ok(()) }).unwrap();
        assert_eq!(calls.len(), 1); assert!(calls[0].1.is_empty()); assert!(calls[0].0.starts_with("threaddeck-rust:"));
        cleanup(&root);
    }
    #[test] fn lost_reference_acknowledgement_keeps_guard_and_intent_for_idempotent_reconciliation() {
        let root = std::env::temp_dir().join(format!("rune-refs-{}", uuid::Uuid::new_v4())); private_dir(&root.join("drafts")).unwrap();
        let mut record = Record::default(); record.data.files.push(crate::composer::File { id: uuid::Uuid::new_v4().to_string(), name: "kept.txt".into(), available: false, audio_prompt: false, size:None });
        private_dir(&root.join("upload-references/guards")).unwrap(); let key = uuid::Uuid::new_v4();
        let guard = root.join(format!("upload-references/guards/{key}.json")); atomic(&guard, &Guard { owner: format!("threaddeck-rust-upload:{key}"), id: Some(record.data.files[0].id.clone()) }).unwrap();
        atomic(&root.join("drafts/1580548865910898688.json"), &record).unwrap();
        assert!(synchronize_with(&root, |_, _| Err("lost acknowledgement".into())).is_err());
        assert_eq!(json_files(&root.join("upload-references/owners")).unwrap().len(), 1);
        assert!(guard.exists());
        synchronize_with(&root, |_, _| Ok(())).unwrap();
        assert!(!guard.exists());
        fs::write(root.join("drafts/1580548865910898688.json"), b"broken").unwrap(); let mut called = false;
        assert!(synchronize_with(&root, |_, _| { called = true; Ok(()) }).is_err()); assert!(!called); cleanup(&root);
    }
    #[test] fn uncertain_deliveries_are_protected_until_their_journal_is_removed_and_unknown_uploads_are_kept() {
        let root = std::env::temp_dir().join(format!("rune-refs-{}", uuid::Uuid::new_v4())); private_dir(&root.join("operations")).unwrap(); private_dir(&root.join("upload-references/guards")).unwrap();
        let operation = uuid::Uuid::new_v4().to_string(); let file = uuid::Uuid::new_v4().to_string();
        let journal = root.join(format!("operations/{operation}.json"));
        atomic(&journal, &Outgoing { id: operation.clone(), thread: "1580548865910898688".into(), text: "Kept".into(), files: vec![crate::composer::File { id: file.clone(), name: "kept.txt".into(), available: false, audio_prompt: false, size:None }], delivery: "send".into(), state: "unknown".into(), error: None, message_ids: vec![], created_thread: None, created_session: None }).unwrap();
        let key = uuid::Uuid::new_v4(); let guard = root.join(format!("upload-references/guards/{key}.json")); atomic(&guard, &Guard { owner: format!("threaddeck-rust-upload:{key}"), id: None }).unwrap();
        let mut calls = vec![]; synchronize_with(&root, |owner, ids| { calls.push((owner.to_owned(), ids.to_vec())); Ok(()) }).unwrap();
        assert_eq!(calls.len(), 1); assert!(calls[0].0.ends_with(&format!(":delivery-{operation}"))); assert_eq!(calls[0].1, vec![file]); assert!(guard.exists());
        fs::remove_file(journal).unwrap(); calls.clear(); synchronize_with(&root, |owner, ids| { calls.push((owner.to_owned(), ids.to_vec())); Ok(()) }).unwrap();
        assert_eq!(calls.len(), 1); assert!(calls[0].1.is_empty()); assert!(guard.exists()); cleanup(&root);
    }
    fn cleanup(root: &Path) { for entry in fs::read_dir(root).unwrap() { let path = entry.unwrap().path(); if path.is_dir() { cleanup(&path); } else { fs::remove_file(path).unwrap(); } } fs::remove_dir(root).unwrap(); }
}
