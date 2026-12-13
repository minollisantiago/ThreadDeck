//! Optional local pins. Change one key under an OS lock instead of rewriting a
//! stale window's preferences over newer pins from another window.
use std::{collections::HashSet, fs, io::{Read, Write}, path::Path};
#[derive(Default)] pub struct Pins { pub ids: HashSet<String>, pub error: Option<String> }
impl Pins {
    pub fn new(demo: bool) -> Self { if demo { Self::default() } else { match read(&crate::appearance::state_directory().join("pins.json")) {
        Ok(ids) => Self { ids, error: None }, Err(error) => Self { ids: HashSet::new(), error: Some(format!("Pinned threads unavailable: {error}")) }
    } } }
}
pub(crate) fn read(path: &Path) -> Result<HashSet<String>, String> {
    let file = match fs::File::open(path) { Ok(file) => file, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(HashSet::new()), Err(e) => return Err(e.to_string()) };
    let mut bytes = Vec::new(); file.take(1024 * 1024 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() > 1024 * 1024 { return Err("Pinned threads exceed the preference size limit".into()); }
    let mut ids: HashSet<String> = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    ids.retain(|id| crate::identity::valid_id(id)); Ok(ids)
}
pub(crate) fn set(path: &Path, id: &str, pinned: bool) -> Result<HashSet<String>, String> {
    if !crate::identity::valid_id(id) { return Err("Invalid pinned thread".into()); }
    let root = path.parent().ok_or("Pinned preference directory unavailable")?; fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let lock = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path.with_extension("lock")).map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?; let mut ids = read(path)?;
    if pinned { ids.insert(id.to_owned()); } else { ids.remove(id); }
    let temporary = root.join(format!("pins-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| { let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
        file.write_all(&serde_json::to_vec(&ids)?)?; file.sync_all()?; drop(file); fs::rename(&temporary, path) })();
    if let Err(e) = result { let _ = fs::remove_file(temporary); return Err(e.to_string()); } drop(lock); Ok(ids)
}
pub fn sync(s: &mut crate::State) {
    if s.demo { return; }
    match read(&crate::appearance::state_directory().join("pins.json")) { Ok(ids) => { s.pins.ids = ids; s.pins.error = None; }, Err(error) => s.pins.error = Some(format!("Pinned threads unavailable: {error}")) }
}
pub fn toggle(s: &mut crate::State) {
    let Some(id) = s.thread.clone() else { return; }; toggle_for(s, &id);
}
pub fn toggle_for(s: &mut crate::State, id: &str) {
    if !crate::identity::valid_id(id) { return; }
    let id = id.to_owned(); let pinned = !s.pins.ids.contains(&id);
    if s.demo { if pinned { s.pins.ids.insert(id); } else { s.pins.ids.remove(&id); } return; }
    match set(&crate::appearance::state_directory().join("pins.json"), &id, pinned) {
        Ok(ids) => { s.pins.ids = ids; s.pins.error = None; }, Err(error) => s.pins.error = Some(format!("Could not save pinned thread: {error}"))
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn changing_one_pin_preserves_other_windows_pins_and_supports_unpinning() {
        let root = std::env::temp_dir().join(format!("rune-pins-{}", uuid::Uuid::new_v4())); let path = root.join("pins.json");
        let a = "1580548865910898688"; let b = "1580548865910898689";
        set(&path, a, true).unwrap(); set(&path, b, true).unwrap();
        assert_eq!(read(&path).unwrap().len(), 2); set(&path, a, false).unwrap();
        assert_eq!(read(&path).unwrap(), HashSet::from([b.to_owned()])); assert!(set(&path, "../invalid", true).is_err());
        for entry in fs::read_dir(&root).unwrap() { fs::remove_file(entry.unwrap().path()).unwrap(); } fs::remove_dir(root).unwrap();
    }
}
