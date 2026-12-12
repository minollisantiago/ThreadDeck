//! One outstanding workspace mutation per backend/namespace, across processes.
//! Claim durably before dispatch; reopening a journal grants GET, never POST.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, io::{Read, Write}, path::PathBuf};

#[derive(Clone, Serialize, Deserialize)]
pub struct Record { pub request: Value, pub receipt: Option<Value> }
#[derive(Clone)]
pub struct Journal { root: PathBuf }
impl Journal {
    pub fn new(namespace: &str, port: u16) -> Self {
        assert!(namespace.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'));
        let state = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_STATE_HOME")).map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
        Self { root: state.join("ThreadDeckRunePrototype").join(format!("{namespace}-{port}")) }
    }
    fn lock(&self) -> Result<fs::File, String> {
        fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&self.root, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?; }
        let mut options = fs::OpenOptions::new(); options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
        let lock = options.open(self.root.join("journal.lock")).map_err(|e| e.to_string())?;
        lock.lock().map_err(|e| e.to_string())?; Ok(lock)
    }
    fn read(&self) -> Result<Option<Record>, String> {
        let file = match fs::File::open(self.root.join("current.json")) { Ok(file) => file, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None), Err(e) => return Err(e.to_string()) };
        let mut bytes = Vec::new(); file.take(1024 * 1024 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        if bytes.len() > 1024 * 1024 { return Err("Operation journal exceeds safety limit".into()); }
        let record: Record = serde_json::from_slice(&bytes).map_err(|e| format!("Operation journal unreadable; delivery locked: {e}"))?;
        request_id(&record.request)?; Ok(Some(record))
    }
    fn write(&self, record: &Record) -> Result<(), String> {
        let bytes = serde_json::to_vec(record).map_err(|e| e.to_string())?;
        if bytes.len() > 1024 * 1024 { return Err("Operation exceeds journal safety limit".into()); }
        let tmp = self.root.join(format!("{}.tmp", uuid::Uuid::new_v4()));
        let mut options = fs::OpenOptions::new(); options.create_new(true).write(true);
        #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
        let result = (|| { let mut file = options.open(&tmp)?; file.write_all(&bytes)?; file.sync_all()?; drop(file); fs::rename(&tmp, self.root.join("current.json"))?;
            #[cfg(unix)] fs::File::open(&self.root)?.sync_all()?;
            Ok::<_, std::io::Error>(()) })();
        if let Err(e) = result { let _ = fs::remove_file(tmp); return Err(e.to_string()); } Ok(())
    }
    pub fn load(&self) -> Result<Option<Record>, String> { let _lock = self.lock()?; self.read() }
    pub fn claim(&self, request: Value) -> Result<Record, String> {
        request_id(&request)?; let _lock = self.lock()?;
        if self.read()?.is_some() { return Err("Another window has an operation. Reconcile and dismiss its result before starting another.".into()); }
        let record = Record { request, receipt: None }; self.write(&record)?; Ok(record)
    }
    /// Atomically check a related journal before claiming. Stable lock ordering
    /// prevents competing windows from slipping a mutation between check/claim.
    pub fn claim_with(&self, request: Value, other: &Journal, check: impl FnOnce(Option<Record>) -> Result<(), String>) -> Result<Record, String> {
        request_id(&request)?;
        if self.root == other.root { return Err("Related journals must be distinct".into()); }
        let (first, second) = if self.root < other.root { (self, other) } else { (other, self) };
        let _first = first.lock()?; let _second = second.lock()?;
        check(other.read()?)?;
        if self.read()?.is_some() { return Err("Another window has a retained operation; inspect it before continuing".into()); }
        let record = Record { request, receipt: None }; self.write(&record)?; Ok(record)
    }
    pub fn receipt(&self, id: &str, receipt: Value) -> Result<(), String> {
        let _lock = self.lock()?; let mut record = self.read()?.ok_or("Operation already dismissed")?;
        if request_id(&record.request)? != id || receipt["id"].as_str() != Some(id) { return Err("Different operation receipt".into()); }
        // Never regress a confirmed final receipt because another window had a
        // slower GET in flight. Final evidence beats unknown local-error clocks;
        // timestamps order only provisional updates, never undo confirmation.
        if let Some(old) = &record.receipt {
            let final_state = |v: &Value| matches!(v["state"].as_str(), Some("succeeded" | "failed"));
            if final_state(old) || (!final_state(&receipt) && old["updatedAt"].as_u64().unwrap_or(0) > receipt["updatedAt"].as_u64().unwrap_or(0)) { return Ok(()); }
        }
        record.receipt = Some(receipt); self.write(&record)
    }
    pub fn dismiss(&self, id: &str) -> Result<(), String> {
        let _lock = self.lock()?;
        if self.read()?.as_ref().map(|r| request_id(&r.request)).transpose()? != Some(id) { return Err("Operation changed in another window; refresh before dismissing".into()); }
        fs::remove_file(self.root.join("current.json")).map_err(|e| e.to_string())
    }
}
pub fn request_id(value: &Value) -> Result<&str, String> {
    let id = value["requestId"].as_str().ok_or("Missing request UUID")?;
    let parsed = uuid::Uuid::parse_str(id).map_err(|_| "Invalid request UUID")?;
    if parsed.to_string() != id { return Err("Request UUID must use canonical lowercase form".into()); } Ok(id)
}

#[cfg(test)] mod tests {
    use super::*;
    fn journal() -> Journal { Journal { root: std::env::temp_dir().join(format!("rune-journal-{}", uuid::Uuid::new_v4())) } }
    fn cleanup(j: &Journal) { for file in fs::read_dir(&j.root).unwrap() { fs::remove_file(file.unwrap().path()).unwrap(); } fs::remove_dir(&j.root).unwrap(); }
    #[test] fn one_shot_claim_survives_restart_and_receipts_never_regress() {
        let j = journal(); let id = uuid::Uuid::new_v4().to_string();
        j.claim(serde_json::json!({"requestId":id,"prompt":"Preserved full café instruction"})).unwrap();
        let other = j.clone(); assert!(other.claim(serde_json::json!({"requestId":uuid::Uuid::new_v4().to_string()})).is_err());
        assert_eq!(other.load().unwrap().unwrap().request["prompt"], "Preserved full café instruction");
        // Local unknown-error clocks are not an ordering authority over exact
        // backend confirmation (including recovery after a lost response).
        j.receipt(&id, serde_json::json!({"id":id,"state":"unknown","updatedAt":999999})).unwrap();
        j.receipt(&id, serde_json::json!({"id":id,"state":"succeeded","updatedAt":2})).unwrap();
        other.receipt(&id, serde_json::json!({"id":id,"state":"running","updatedAt":3})).unwrap();
        assert_eq!(j.load().unwrap().unwrap().receipt.unwrap()["state"], "succeeded");
        assert!(j.dismiss(&uuid::Uuid::new_v4().to_string()).is_err()); j.dismiss(&id).unwrap(); assert!(j.load().unwrap().is_none()); cleanup(&j);
    }
    #[test] fn simultaneous_windows_only_one_can_claim_and_corruption_blocks_dispatch() {
        let j = journal(); let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let workers: Vec<_> = (0..2).map(|_| { let j = j.clone(); let barrier = barrier.clone(); std::thread::spawn(move || { barrier.wait(); j.claim(serde_json::json!({"requestId":uuid::Uuid::new_v4().to_string()})).is_ok() }) }).collect();
        assert_eq!(workers.into_iter().filter_map(|w| w.join().unwrap().then_some(())).count(), 1);
        fs::write(j.root.join("current.json"), b"broken").unwrap(); assert!(j.load().is_err()); assert!(j.claim(serde_json::json!({"requestId":uuid::Uuid::new_v4().to_string()})).is_err()); cleanup(&j);
    }
    #[test] fn related_journal_checks_are_atomic_across_opposing_claims() {
        let a = journal(); let b = journal(); let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let workers: Vec<_> = [(a.clone(), b.clone()), (b.clone(), a.clone())].into_iter().map(|(own, other)| {
            let barrier = barrier.clone(); std::thread::spawn(move || {
                barrier.wait(); own.claim_with(serde_json::json!({"requestId":uuid::Uuid::new_v4().to_string()}), &other, |r| if r.is_some() { Err("Related guard exists".into()) } else { Ok(()) }).is_ok()
            })
        }).collect();
        assert_eq!(workers.into_iter().filter_map(|w| w.join().unwrap().then_some(())).count(), 1);
        cleanup(&a); cleanup(&b);
    }
}
