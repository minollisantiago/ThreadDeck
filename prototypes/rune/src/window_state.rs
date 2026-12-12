//! Persist OS-confirmed placement through Rune's supported restore API. Do not
//! infer restore bounds from maximized geometry or implement monitor/DPI math.
use crate::State;
use rune::{App, Tx, WindowHandle, WindowPlacement};
use serde::{Deserialize, Serialize};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}, time::{Duration, Instant}};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(remote = "WindowPlacement")]
struct Placement {
    position: (i32, i32), content_position: (i32, i32), content_size: (u32, u32), scale: f64,
    maximized: bool, minimized: bool, full_screen: bool,
    restore: Option<((i32, i32), (u32, u32))>, display: Option<((i32, i32), (u32, u32))>, work_area: Option<((i32, i32), (u32, u32))>,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Saved { version: u8, #[serde(with = "Placement")] placement: WindowPlacement }
pub struct Store { key: String, last: Option<Saved>, dirty: bool, due: Option<Instant>, pub handle: Option<WindowHandle> }
fn valid_key(key: &str) -> bool { key == "main" || key.strip_prefix("thread-").is_some_and(crate::identity::valid_id) }
pub fn enabled() -> bool { !std::env::args().any(|arg| ["--demo", "--stress", "--replay", "--script", "--snap", "--tree"].contains(&arg.as_str())) }
fn path(key: &str) -> Result<PathBuf, String> {
    if !valid_key(key) { return Err("Invalid window placement key".into()); }
    Ok(crate::appearance::state_directory().join("window-placements").join(format!("{key}.json")))
}
fn valid(p: &WindowPlacement) -> bool {
    let size = p.restore.map_or(p.content_size, |(_, size)| size);
    (0.25..=8.0).contains(&p.scale) && p.scale.is_finite() && size.0 > 0 && size.1 > 0 && size.0 <= 32768 && size.1 <= 32768
        && [p.position.0, p.position.1].iter().all(|value| value.unsigned_abs() < 1_000_000)
        && p.restore.is_none_or(|(position, _)| [position.0, position.1].iter().all(|value| value.unsigned_abs() < 1_000_000))
}
fn load(path: &Path) -> Result<Option<Saved>, String> {
    let file = match fs::File::open(path) { Ok(file) => file, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None), Err(e) => return Err(e.to_string()) };
    let mut bytes = vec![]; file.take(65537).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() > 65536 { return Err("Window placement exceeds the safety limit".into()); }
    let saved: Saved = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if saved.version != 1 || !valid(&saved.placement) { return Err("Unsupported or invalid saved window placement".into()); } Ok(Some(saved))
}
fn write(path: &Path, saved: &Saved) -> Result<(), String> {
    let root = path.parent().ok_or("Missing window placement directory")?; fs::create_dir_all(root).map_err(|e| e.to_string())?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(root, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?; }
    let lock = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path.with_extension("lock")).map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| { let mut options = fs::OpenOptions::new(); options.write(true).create_new(true);
        #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
        let mut file = options.open(&temporary)?; file.write_all(&serde_json::to_vec(saved)?)?; file.sync_all()?; drop(file); fs::rename(&temporary, path) })();
    if let Err(error) = result { let _ = fs::remove_file(temporary); return Err(error.to_string()); } Ok(())
}
impl Store {
    pub fn new(key: String) -> Self { Self { key, last: None, dirty: false, due: None, handle: None } }
    fn observe(&mut self, placement: WindowPlacement) {
        // Never replace normal/maximized restore geometry with fullscreen or
        // minimized coordinates. Reopening always shows a usable window.
        if placement.minimized || placement.full_screen || !valid(&placement) { return; }
        if self.last.is_some_and(|old| old.placement == placement) { return; }
        self.last = Some(Saved { version: 1, placement }); self.dirty = true;
        self.due = Some(Instant::now() + Duration::from_millis(350));
    }
    fn flush(&mut self) -> Result<(), String> {
        if !self.dirty { return Ok(()); }
        if let Some(saved) = self.last { write(&path(&self.key)?, &saved)?; }
        self.dirty = false; self.due = None; Ok(())
    }
}
pub fn restore(app: App<State>, key: &str) -> App<State> {
    if !enabled() { return app; }
    match path(key).and_then(|path| load(&path)) {
        Ok(Some(saved)) => app.window_placement(saved.placement),
        Ok(None) => app,
        Err(error) => { eprintln!("Window placement ignored: {error}"); app }
    }
}
pub fn observe(s: &mut State, placement: WindowPlacement, tx: &mut Tx) -> bool {
    if enabled() { s.window_state.observe(placement); if s.window_state.dirty { tx.wake_after(Duration::from_millis(350)); } } false
}
pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    if !enabled() { return false; }
    if let Some(due) = s.window_state.due {
        if Instant::now() < due { tx.wake_after(due.saturating_duration_since(Instant::now())); }
        else if let Err(error) = s.window_state.flush() { s.shell.error = Some(format!("Window placement could not be saved: {error}")); s.window_state.due = Some(Instant::now() + Duration::from_secs(10)); return true; }
    } false
}
pub fn flush(s: &mut State) {
    if !enabled() { return; }
    if let Some(placement) = s.window_state.handle.as_ref().and_then(WindowHandle::placement) { s.window_state.observe(placement); }
    if let Err(error) = s.window_state.flush() { s.shell.error = Some(format!("Window placement could not be saved: {error}")); eprintln!("{error}"); }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn placements_keep_os_restore_geometry_and_reject_unusable_data() {
        let p = WindowPlacement { position: (-1920, 0), content_size: (1920, 1080), scale: 1.25, maximized: true, restore: Some(((-1800, 30), (1200, 800))), ..Default::default() };
        let bytes = serde_json::to_vec(&Saved { version: 1, placement: p }).unwrap(); let restored: Saved = serde_json::from_slice(&bytes).unwrap(); assert_eq!(restored.placement, p);
        assert!(valid(&p)); assert!(!valid(&WindowPlacement { scale: 0.0, ..p })); assert!(!valid(&WindowPlacement { restore: Some(((0,0),(0,0))), ..p }));
        assert!(!valid_key("../main")); assert!(valid_key("thread-1580548865910898688"));
    }
    #[test] fn minimizing_and_fullscreen_never_overwrite_the_restorable_frame() {
        let p = WindowPlacement { position: (90, 70), content_size: (1200, 800), scale: 1.0, ..Default::default() };
        let mut store = Store::new("main".into()); store.observe(p);
        store.observe(WindowPlacement { minimized: true, position: (-32000,-32000), content_size: (0,0), ..p });
        store.observe(WindowPlacement { full_screen: true, content_size: (1920,1080), ..p });
        assert_eq!(store.last.unwrap().placement, p);
    }
    #[test] fn placement_files_roundtrip_and_corruption_is_not_treated_as_valid_geometry() {
        let root = std::env::temp_dir().join(format!("rune-placement-{}", uuid::Uuid::new_v4())); let file = root.join("main.json");
        let saved = Saved { version: 1, placement: WindowPlacement { scale: 1.0, content_size: (1200,800), ..Default::default() } };
        write(&file, &saved).unwrap(); assert_eq!(load(&file).unwrap().unwrap().placement, saved.placement);
        fs::write(&file, b"broken").unwrap(); assert!(load(&file).is_err());
        for entry in fs::read_dir(&root).unwrap() { fs::remove_file(entry.unwrap().path()).unwrap(); } fs::remove_dir(root).unwrap();
    }
}
