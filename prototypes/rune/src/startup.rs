//! Own only a service-supervisor lease. Never kill or replace external services.
use crate::State;
use rune::{El, TextStyle, col, el, text};
use serde::Deserialize;
use std::{fs, io::{BufRead, BufReader, Write}, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, Mutex, OnceLock, Weak, mpsc}, thread, time::{Duration, Instant, SystemTime}};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config { distro: String, root: String, node: String, node_path: String, pub port: u16, windows_directory: String, wsl_directory: String }
fn quote(value: &str) -> String { format!("'{}'", value.replace('\'', "'\\''")) }
impl Config {
    fn validate(&self) -> Result<(), String> {
        if self.port < 1024 { return Err("Startup port must be between 1024 and 65535".into()); }
        for value in [&self.distro, &self.root, &self.node, &self.node_path, &self.windows_directory, &self.wsl_directory] {
            if value.is_empty() || value.len() > 8192 || value.contains(['\r', '\n', '\0']) { return Err("Invalid startup configuration. Reinstall the Rust shortcut.".into()); }
        }
        if !self.root.starts_with('/') || !self.node.starts_with('/') || !self.wsl_directory.starts_with('/') { return Err("Service paths must be absolute backend-machine paths".into()); }
        Ok(())
    }
    fn arguments(&self, lease: &str) -> Vec<String> {
        vec!["--distribution".into(), self.distro.clone(), "--cd".into(), self.root.clone(), "--exec".into(), "/bin/sh".into(), "-c".into(),
            format!("export PATH={} THREADDECK_STARTUP_LEASE={} PORT={}; exec {} {}", quote(&self.node_path), quote(lease), self.port, quote(&self.node), quote(&format!("{}/scripts/services.mjs", self.root)))]
    }
}
#[derive(Clone, Debug, PartialEq)] pub struct Status { pub stages: [String; 3], pub ready: bool, pub error: Option<String> }
impl Default for Status { fn default() -> Self { Self { stages: ["Starting Windows Subsystem for Linux".into(), "Waiting for Linux".into(), "Waiting for Linux".into()], ready: false, error: None } } }
#[derive(Deserialize)] struct Event { phase: String, state: String, #[serde(default)] detail: String }
fn progress(status: &mut Status, flags: &mut [bool; 3], line: &str) {
    let Some(raw) = line.strip_prefix("THREADDECK_STARTUP ") else { return; };
    let Ok(event) = serde_json::from_str::<Event>(raw) else { return; };
    let Some(index) = ["wsl", "backend", "kimaki"].iter().position(|phase| *phase == event.phase) else { return; };
    if !["pending", "working", "ready"].contains(&event.state.as_str()) { return; }
    status.stages[index] = event.detail.chars().take(2048).collect(); flags[index] = event.state == "ready";
}
enum Message { Retry, Stop, Line(u64, String) }
pub struct Startup { pub configured: bool, pub port: Option<u16>, status: Arc<Mutex<Status>>, sender: Option<mpsc::Sender<Message>>, pub log: PathBuf }
impl Drop for Startup { fn drop(&mut self) { if let Some(sender) = &self.sender { let _ = sender.send(Message::Stop); } } }
impl Startup {
    pub fn status(&self) -> Status { self.status.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn retry(&self) { if let Some(sender) = &self.sender { let _ = sender.send(Message::Retry); } }
    pub fn can_retry(&self) -> bool { self.sender.is_some() }
}
static CURRENT: OnceLock<Mutex<Weak<Startup>>> = OnceLock::new();
pub fn shared(demo: bool) -> Arc<Startup> {
    if demo { return create(None); }
    let mut current = CURRENT.get_or_init(|| Mutex::new(Weak::new())).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(startup) = current.upgrade() { return startup; }
    let path = std::env::args().find_map(|arg| arg.strip_prefix("--launch-services=").map(PathBuf::from));
    let startup = create(path); *current = Arc::downgrade(&startup); startup
}
fn create(path: Option<PathBuf>) -> Arc<Startup> {
    let configured = path.is_some(); let log = crate::appearance::state_directory().join("desktop-startup.log");
    let status = Arc::new(Mutex::new(Status::default()));
    let mut result = Startup { configured, port: None, status: status.clone(), sender: None, log: log.clone() };
    if let Some(path) = path {
        let config = (|| { use std::io::Read; let mut bytes = Vec::new(); fs::File::open(&path)?.take(65537).read_to_end(&mut bytes)?; Ok::<_, std::io::Error>(bytes) })().map_err(|e| format!("Could not read startup configuration: {e}"))
            .and_then(|bytes| if bytes.len() > 65536 { Err("Startup configuration is too large".into()) } else { serde_json::from_slice::<Config>(&bytes).map_err(|e| e.to_string()) })
            .and_then(|config| { config.validate()?; Ok(config) });
        match config {
            Ok(config) if cfg!(target_os = "windows") => {
                result.port = Some(config.port); let (sender, receiver) = mpsc::channel(); result.sender = Some(sender.clone());
                thread::spawn(move || supervise(config, status, log, sender, receiver));
            },
            Ok(_) => result.status.lock().unwrap().error = Some("Automatic WSL service startup is supported by the Windows Rust client only.".into()),
            Err(error) => result.status.lock().unwrap().error = Some(error),
        }
    } Arc::new(result)
}
struct Run { child: Child, lease: PathBuf }
impl Drop for Run {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.lease); // Existing services are not owned by this lease.
        let end = Instant::now() + Duration::from_secs(8);
        while Instant::now() < end { if self.child.try_wait().ok().flatten().is_some() { return; } thread::sleep(Duration::from_millis(50)); }
        let _ = self.child.kill(); let _ = self.child.wait(); // Only our own wsl.exe wrapper.
    }
}
fn spawn(config: &Config, sender: &mpsc::Sender<Message>, generation: u64) -> Result<Run, String> {
    let name = format!("rust-startup-{}.lease", uuid::Uuid::new_v4());
    let lease = PathBuf::from(&config.windows_directory).join(&name);
    fs::create_dir_all(&config.windows_directory).map_err(|e| e.to_string())?;
    fs::OpenOptions::new().write(true).create_new(true).open(&lease).map_err(|e| e.to_string())?;
    let mut command = Command::new("wsl.exe"); command.args(config.arguments(&format!("{}/{}", config.wsl_directory, name))).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
    let child = command.spawn();
    let mut child = match child { Ok(child) => child, Err(e) => { let _ = fs::remove_file(lease); return Err(format!("Could not start WSL: {e}")); } };
    fn reader(stream: impl std::io::Read + Send + 'static, sender: mpsc::Sender<Message>, generation: u64) {
        thread::spawn(move || {
            let mut reader = BufReader::new(stream); let mut line = Vec::new();
            loop {
                use std::io::Read; line.clear();
                match reader.by_ref().take(65536).read_until(b'\n', &mut line) { Ok(0) | Err(_) => break, _ => {} }
                let _ = sender.send(Message::Line(generation, String::from_utf8_lossy(&line).into_owned()));
            }
        });
    }
    if let Some(stdout) = child.stdout.take() { reader(stdout, sender.clone(), generation); }
    if let Some(stderr) = child.stderr.take() { reader(stderr, sender.clone(), generation); }
    Ok(Run { child, lease })
}
fn supervise(config: Config, status: Arc<Mutex<Status>>, log: PathBuf, sender: mpsc::Sender<Message>, receiver: mpsc::Receiver<Message>) {
    let _ = fs::create_dir_all(log.parent().unwrap());
    if fs::metadata(&log).is_ok_and(|m| m.len() > 2 * 1024 * 1024) { let _ = fs::write(&log, b""); }
    let mut generation = 0; let mut run: Option<Run> = None; let mut flags = [false; 3]; let mut began = Instant::now(); let mut probe = Instant::now();
    let _ = sender.send(Message::Retry);
    loop {
        match receiver.recv_timeout(Duration::from_millis(500)) {
            Ok(Message::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Message::Retry) => {
                // Ignore repeated Retry while an attempt is already in progress.
                if run.is_some() && status.lock().unwrap().error.is_none() { continue; }
                run.take(); generation += 1; flags = [false; 3]; began = Instant::now(); *status.lock().unwrap() = Status::default();
                match spawn(&config, &sender, generation) { Ok(child) => run = Some(child), Err(error) => status.lock().unwrap().error = Some(error) }
            },
            Ok(Message::Line(revision, line)) if revision == generation => {
                if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&log) { let _ = file.write_all(line.as_bytes()); }
                progress(&mut status.lock().unwrap(), &mut flags, line.trim_end());
            },
            _ => {}
        }
        if let Some(child) = run.as_mut() {
            let error = match child.child.try_wait() { Ok(Some(code)) => Some(format!("The WSL supervisor stopped ({code}). Open the startup log.")), Err(e) => Some(e.to_string()), _ => None };
            if let Some(error) = error { status.lock().unwrap().error = Some(error); run.take(); continue; }
            if let Ok(file) = fs::OpenOptions::new().write(true).open(&child.lease) { let _ = file.set_times(fs::FileTimes::new().set_modified(SystemTime::now())); }
            if !status.lock().unwrap().ready && flags.iter().all(|flag| *flag) && probe.elapsed() >= Duration::from_secs(1) {
                // Stay well below the supervisor lease's ten-second expiry.
                probe = Instant::now();
                let config_http = ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(Duration::from_millis(1500))).build();
                let ready = ureq::Agent::new_with_config(config_http).get(format!("http://127.0.0.1:{}/api/snapshot", config.port)).call()
                    .and_then(|mut response| response.body_mut().with_config().limit(1024 * 1024).read_json::<serde_json::Value>()).is_ok_and(|value| value["projects"].is_array());
                if ready { status.lock().unwrap().ready = true; }
            }
            if !status.lock().unwrap().ready && began.elapsed() > Duration::from_secs(180) { status.lock().unwrap().error = Some("Startup timed out. Check the log and retry; existing services will not be replaced.".into()); run.take(); }
        }
    }
}
pub fn view(s: &State, reduced: bool) -> Option<El> {
    if !s.startup.configured { return None; } let status = s.startup.status(); if status.ready && status.error.is_none() { return None; }
    let t = s.preferences.theme(); let mut content = col().key("desktop-startup").role("region").label("ThreadDeck startup").w_full().max_w(620.0).padding(28.0).gap(20.0).radius(14.0).fill(t.surface)
        .child(text("Starting ThreadDeck Rust").font(TextStyle::new(20.0, 500.0)).color(t.text));
    for (name, detail) in ["WSL", "Dashboard", "Kimaki"].into_iter().zip(status.stages) { content = content.child(text(format!("{name} · {detail}")).role("status").font(TextStyle::new(12.0, 400.0)).color(t.muted).w_full().wrap()); }
    if let Some(error) = status.error { content = content.child(text(error).role("alert").font(TextStyle::new(12.0, 400.0)).color(t.danger).w_full().wrap())
        .child(crate::session_controls::button(s, "retry-desktop-startup", "Retry startup", |s, _| s.startup.retry()).disabled(!s.startup.can_retry())); }
    content = content.child(crate::session_controls::button(s, "open-startup-log", "Open startup log", |s, tx| {
        if let Err(error) = tx.open_path(&s.startup.log) { s.shell.error = Some(format!("Could not open startup log: {error}")); }
    }));
    if let Some(error) = &s.shell.error { content = content.child(text(error.clone()).role("alert").font(TextStyle::new(12.0, 400.0)).color(t.danger).w_full().wrap()); }
    if !reduced { content = content.child(crate::session_controls::button(s, "startup-loom-pause", if s.startup_loom.paused() { "Resume animation" } else { "Pause animation" }, |s, tx| s.startup_loom.toggle(tx.t()))); }
    Some(el().w_full().h_full().fill(t.ground)
        .child(crate::loading_loom::background(s, true, reduced))
        .child(el().w_full().h_full().center().padding(24.0).child(content)))
}

#[cfg(test)]
pub(crate) fn fixture() -> Arc<Startup> {
    let mut startup = create(None);
    Arc::get_mut(&mut startup).unwrap().configured = true;
    startup
}

#[cfg(test)] mod tests {
    use super::*;
    fn config() -> Config { Config { distro: "Ubuntu".into(), root: "/home/O'Brien/Thread Deck".into(), node: "/usr/bin/node".into(), node_path: "/usr/bin:/bin".into(), port: 43127, windows_directory: "C:\\Client".into(), wsl_directory: "/mnt/c/Client".into() } }
    #[test] fn service_launch_is_quoted_and_only_targets_the_existing_supervisor() {
        let config = config(); config.validate().unwrap(); let args = config.arguments("/mnt/c/A B/lease");
        assert_eq!(args[0], "--distribution"); assert_eq!(args[5], "/bin/sh"); assert!(args[7].contains("O'\\''Brien/Thread Deck/scripts/services.mjs"));
        assert!(args[7].contains("THREADDECK_STARTUP_LEASE='/mnt/c/A B/lease'")); assert!(!args[7].contains("desktop.mjs")); assert!(!args[7].contains("restart"));
    }
    #[test] fn malformed_configs_and_untrusted_protocol_lines_do_not_confirm_readiness() {
        let mut config = config(); config.port = 1; assert!(config.validate().is_err()); config.port = 43127; config.root.push('\n'); assert!(config.validate().is_err());
        let mut status = Status::default(); let mut flags = [false; 3];
        for line in ["not protocol", "THREADDECK_STARTUP {}", "THREADDECK_STARTUP {\"phase\":\"other\",\"state\":\"ready\"}"] { progress(&mut status, &mut flags, line); }
        assert_eq!(flags, [false; 3]); progress(&mut status, &mut flags, "THREADDECK_STARTUP {\"phase\":\"kimaki\",\"state\":\"ready\",\"detail\":\"Reusing existing bot\"}"); assert_eq!(flags, [false, false, true]); assert!(!status.ready);
    }
    #[test] fn release_removes_only_the_owned_lease_and_reaps_its_own_child() {
        let path = std::env::temp_dir().join(format!("rune-owned-{}.lease", uuid::Uuid::new_v4())); fs::write(&path, b"").unwrap();
        #[cfg(unix)] let child = Command::new("sh").args(["-c", "exit 0"]).spawn().unwrap();
        #[cfg(windows)] let child = Command::new("cmd").args(["/C", "exit", "0"]).spawn().unwrap();
        drop(Run { child, lease: path.clone() }); assert!(!path.exists());
    }
}
