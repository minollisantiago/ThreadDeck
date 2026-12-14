//! One process-wide native tray and transition model, shared by every window.
//! Native callbacks enqueue data; only the Rune UI thread touches client state.
use crate::{State, client::{Session, Snapshot}};
use rune::{AppHandle, El, TextStyle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx, WindowHandle, col, text};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::{HashMap, HashSet}, fs, rc::Rc, sync::mpsc};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences { pub paused: bool, pub completion_alerts: bool, pub attention_alerts: bool, pub sounds: bool, pub close_to_tray: bool }
impl Default for Preferences { fn default() -> Self { Self { paused: false, completion_alerts: true, attention_alerts: true, sounds: true, close_to_tray: false } } }
#[derive(Clone, Debug, PartialEq)] pub enum Kind { Response, Attention, Disconnected }
#[derive(Clone, Debug)] #[cfg_attr(not(windows), allow(dead_code))] pub struct Alert { pub thread: Option<String>, pub title: String, pub body: String, pub kind: Kind }
#[derive(Default)] pub struct Model { connected: bool, ever_connected: bool, previous: HashMap<String, (String, u64)>, pub sessions: Vec<(String, Session)> }
impl Model {
    pub fn update(&mut self, snapshot: &Snapshot, viewing: &HashSet<String>, reads: &HashMap<String, u64>) -> Vec<Alert> {
        if snapshot.health.as_deref() != Some("connected") {
            let alert = self.connected && self.ever_connected; self.connected = false;
            return if alert { vec![Alert { thread: None, title: "ThreadDeck Rust disconnected".into(), body: "Local source unavailable. Reconnecting automatically.".into(), kind: Kind::Disconnected }] } else { vec![] };
        }
        let mut next = HashMap::new(); let mut alerts = vec![]; self.sessions.clear();
        for project in &snapshot.projects { for session in &project.sessions {
            let Some(id) = session.thread_id.as_ref() else { continue; };
            self.sessions.push((project.name.clone(), session.clone()));
            let response = session.response_at.unwrap_or(0);
            let old = self.previous.get(id);
            let watermark = if !self.connected || old.is_none() { response.max(snapshot.checked_at.unwrap_or(0)) } else { response.max(old.unwrap().1) };
            if self.connected && let Some((status, last)) = old && !viewing.contains(id) {
                let attention = ["input", "permission"].contains(&session.status.as_str());
                let label = if attention && status != &session.status && snapshot.attention_available { Some(if session.status == "input" { "Needs your input" } else { "Needs approval" }) }
                    else if session.status == "error" && status != "error" { Some("Agent failed") }
                    else if !attention && session.status != "error" && session.agent_count == 0 && response > *last && response > reads.get(id).copied().unwrap_or(0) { Some("Finished responding") } else { None };
                if let Some(label) = label { alerts.push(Alert { thread: Some(id.clone()), title: format!("{} · {label}", project.name), body: session.title.clone(), kind: if label == "Finished responding" { Kind::Response } else { Kind::Attention } }); }
            }
            next.insert(id.clone(), (session.status.clone(), watermark));
        } }
        self.previous = next; self.connected = true; self.ever_connected = true; alerts
    }
}
#[cfg_attr(not(windows), allow(dead_code))]
enum Event { Tray(TrayEvent), Open(Option<String>), Error(String), QuitResult(String, bool) }
struct Window { handle: WindowHandle, app: AppHandle<State>, primary: bool, id: String }
pub struct Desktop {
    pub preferences: Preferences, pub error: Option<String>, tray: Option<Tray>, windows: Vec<Window>,
    model: Model, views: HashMap<String, String>, reads: HashMap<String, u64>,
    sender: mpsc::Sender<Event>, events: mpsc::Receiver<Event>, installed: bool,
    quitting: Option<(HashSet<String>, bool)>,
}
pub type Shared = Rc<RefCell<Desktop>>;
impl Desktop {
    pub fn new(demo: bool) -> Shared {
        let (sender, events) = mpsc::channel(); let mut preferences = Preferences::default(); let mut error = None;
        if !demo { match fs::read(crate::appearance::state_directory().join("desktop.json")) {
            Ok(bytes) => match serde_json::from_slice(&bytes) { Ok(prefs) => preferences = prefs, Err(e) => error = Some(format!("Desktop preferences unreadable: {e}")) },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}, Err(e) => error = Some(e.to_string())
        } }
        Rc::new(RefCell::new(Self { preferences, error, tray: None, windows: vec![], model: Model::default(), views: HashMap::new(), reads: HashMap::new(), sender, events, installed: false, quitting: None }))
    }
    fn save(&mut self, preferences: Preferences) {
        let root = crate::appearance::state_directory(); let temporary = root.join(format!("desktop-{}.tmp", uuid::Uuid::new_v4()));
        let result = (|| { use std::io::Write; fs::create_dir_all(&root)?; let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
            file.write_all(&serde_json::to_vec(&preferences)?)?; file.sync_all()?; drop(file); fs::rename(&temporary, root.join("desktop.json")) })();
        match result { Ok(()) => { self.preferences = preferences; self.error = None; }, Err(e) => { let _ = fs::remove_file(temporary); self.error = Some(format!("Could not save desktop preferences: {e}")); } }
        self.render_tray();
    }
    fn toggle(&mut self, id: &str) {
        self.toggle_preference(id, true);
    }
    fn toggle_preference(&mut self, id: &str, persist: bool) {
        let mut p = self.preferences.clone(); match id {
            "paused" => p.paused = !p.paused, "completion" => p.completion_alerts = !p.completion_alerts,
            "attention" => p.attention_alerts = !p.attention_alerts, "sounds" => p.sounds = !p.sounds,
            "close-to-tray" if self.tray.as_ref().is_some_and(|tray| tray.host_shown() == Some(true)) => p.close_to_tray = !p.close_to_tray,
            _ => return
        } if persist { self.save(p); } else { self.preferences=p; }
    }
    fn render_tray(&self) {
        let Some(tray) = &self.tray else { return; };
        let working: u64 = self.model.sessions.iter().map(|(_, s)| s.agent_count).sum();
        let attention = self.model.sessions.iter().filter(|(_, s)| ["input", "permission", "error"].contains(&s.status.as_str())).count();
        let unread = self.model.sessions.iter().filter(|(_, s)| s.agent_count == 0 && s.response_at.unwrap_or(0) > s.thread_id.as_ref().and_then(|id| self.reads.get(id)).copied().unwrap_or(0)).count();
        let summary = if self.model.connected { format!("{working} working · {attention} need you · {unread} unread") } else { "Local source unavailable — reconnecting…".into() };
        tray.set_tooltip(format!("ThreadDeck Rust · {summary}"));
        let mut menu = vec![TrayItem::action("open", "Open ThreadDeck Rust"), TrayItem::action("summary", summary).enabled(false)];
        for (project, session) in self.model.sessions.iter().filter(|(_, s)| ["input", "permission", "error"].contains(&s.status.as_str()) || s.response_at.unwrap_or(0) > s.thread_id.as_ref().and_then(|id| self.reads.get(id)).copied().unwrap_or(0)).take(12) {
            if let Some(id) = &session.thread_id { menu.push(TrayItem::action(format!("thread:{id}"), format!("{project} — {}", session.title))); }
        }
        menu.extend([TrayItem::Separator, TrayItem::check("paused", "Pause notifications", self.preferences.paused),
            TrayItem::check("close-to-tray", "Close to tray", self.preferences.close_to_tray), TrayItem::Separator, TrayItem::action("quit", "Quit ThreadDeck Rust")]);
        tray.set_menu(menu);
    }
}
pub fn install(s: &mut State, handle: WindowHandle, app: AppHandle<State>) {
    if s.demo || std::env::args().any(|arg| ["--script", "--snap", "--tree"].contains(&arg.as_str())) { return; }
    let mut desktop = s.desktop.borrow_mut(); desktop.windows.push(Window { handle, app, primary: !s.detached, id: s.desktop_id.clone() });
    if desktop.installed || !cfg!(windows) { return; } desktop.installed = true;
    let sender = desktop.sender.clone(); let wake = s.desktop_waker.clone();
    match TrayIcon::from_png(include_bytes!("../assets/icons/Brand.png")).and_then(|icon| Tray::new(TraySpec::new("ThreadDeck.Rust", "ThreadDeck Rust", icon), move |event| {
        let _ = sender.send(Event::Tray(event)); if let Some(wake) = &wake { wake(); }
    })) { Ok(tray) => { desktop.tray = Some(tray); desktop.render_tray(); }, Err(error) => desktop.error = Some(format!("System tray unavailable: {error}")) }
}
fn open(desktop: &Desktop, id: Option<String>) {
    let target = desktop.windows.iter().filter(|w| !w.handle.is_closed()).max_by_key(|w| w.primary);
    if let Some(window) = target {
        if let Some(id) = id { if let Some((_, session)) = desktop.model.sessions.iter().find(|(_, s)| s.thread_id.as_ref() == Some(&id)) {
            let session = session.clone(); window.app.update(move |s, tx| crate::open_thread(s, session, tx));
        } }
        window.handle.show(); window.handle.focus();
    }
}
pub fn accept(s: &mut State, snapshot: &Snapshot) {
    let mut d = s.desktop.borrow_mut(); let viewing = d.views.values().cloned().collect();
    for (id, at) in &s.seen { d.reads.entry(id.clone()).and_modify(|old| *old = (*old).max(*at)).or_insert(*at); }
    let reads = d.reads.clone(); let mut alerts = d.model.update(snapshot, &viewing, &reads);
    alerts.retain(|alert| !d.preferences.paused && if alert.kind == Kind::Response { d.preferences.completion_alerts } else { d.preferences.attention_alerts });
    d.render_tray();
    if d.tray.is_none() || alerts.is_empty() { return; }
    let alert = if alerts.len() > 1 { Alert { thread: alerts.iter().find(|a| a.kind == Kind::Attention).or(alerts.first()).and_then(|a| a.thread.clone()),
        title: format!("{} agents have updates", alerts.len()), body: "Open ThreadDeck Rust to review responses and requests.".into(), kind: Kind::Attention } } else { alerts.remove(0) };
    let sender = d.sender.clone(); let wake = s.desktop_waker.clone(); let sounds = d.preferences.sounds;
    std::thread::spawn(move || { if let Err(error) = toast(&alert, sounds, sender.clone(), wake.clone(), false) { let _ = sender.send(Event::Error(error)); if let Some(wake) = wake { wake(); } } });
}
pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    let mut d = s.desktop.borrow_mut();
    d.views.remove(&s.desktop_id);
    if s.window_focused && s.window_visible && !s.plugins.visible && !s.proposals.visible && !s.schedules.visible && !s.catch_up.visible && !s.replay_mode && !s.project_browser.open { if let Some(thread) = &s.thread { d.views.insert(s.desktop_id.clone(), thread.clone()); } }
    else { d.views.remove(&s.desktop_id); }
    let mut changed = false;
    while let Ok(event) = d.events.try_recv() { changed = true; match event {
        Event::Tray(TrayEvent::Activate { .. }) | Event::Open(None) => open(&d, None),
        Event::Open(id) => open(&d, id),
        Event::Tray(TrayEvent::Menu(id)) => match id.as_str() {
            "open" => open(&d, None), "quit" => {
                if d.quitting.is_none() {
                    let pending = d.windows.iter().filter(|w| !w.handle.is_closed()).map(|w| w.id.clone()).collect(); d.quitting = Some((pending, true));
                    for window in d.windows.iter().filter(|w| !w.handle.is_closed()) {
                        let sender = d.sender.clone(); let wake = s.desktop_waker.clone();
                        window.app.update(move |s, _| { let safe = crate::draft_store::flush(s); if safe { crate::catch_up::flush(s); } let _ = sender.send(Event::QuitResult(s.desktop_id.clone(), safe)); if let Some(wake) = wake { wake(); } });
                    }
                }
            },
            id if id.starts_with("thread:") => open(&d, Some(id[7..].into())), id => d.toggle(id)
        },
        Event::QuitResult(id, safe) => {
            if let Some((remaining, all_safe)) = d.quitting.as_mut() {
                if remaining.remove(&id) { *all_safe &= safe; }
                if remaining.is_empty() {
                    let quit = *all_safe; d.quitting = None;
                    if quit { drop(d); tx.quit(); return true; }
                    d.error = Some("Resolve unsaved/conflicting drafts in all windows before quitting.".into());
                    s.shell.popup = Some(crate::shell::Popup::Desktop); tx.focus("popup-close", true);
                }
            }
        },
        Event::Error(error) => d.error = Some(error), _ => {}
    } }
    changed
}
pub fn closed(s: &mut State) { let mut d = s.desktop.borrow_mut(); d.views.remove(&s.desktop_id); d.windows.retain(|w| w.id != s.desktop_id); let _ = d.sender.send(Event::QuitResult(s.desktop_id.clone(), true)); }
pub fn disconnected(s: &mut State) { accept(s, &Snapshot { projects: vec![], health: Some("disconnected".into()), last_success_at: None, checked_at: None, attention_available: false }); }
pub fn close_to_tray(s: &mut State) -> bool {
    if s.detached { return false; } let d = s.desktop.borrow();
    if d.preferences.close_to_tray && d.tray.as_ref().is_some_and(|tray| tray.host_shown() == Some(true)) {
        if let Some(window) = d.windows.iter().find(|w| w.primary && !w.handle.is_closed()) { window.handle.hide(); return true; }
    } false
}
pub fn settings(s: &State) -> El {
    if !cfg!(windows) || s.demo { return rune::el(); } let t = s.preferences.theme(); let d = s.desktop.borrow();
    let mut out = col().key("desktop-preferences").w_full().gap(6.0).child(text("Desktop notifications").font(TextStyle::new(12.0, 500.0)).color(t.text));
    for (id, label, checked) in [("paused", "Pause notifications", d.preferences.paused), ("completion", "Completion alerts", d.preferences.completion_alerts),
        ("attention", "Attention and disconnect alerts", d.preferences.attention_alerts), ("sounds", "Notification sounds", d.preferences.sounds), ("close-to-tray", "Close to tray", d.preferences.close_to_tray)] {
        out = out.child(crate::session_controls::button(s, &format!("desktop-{id}"), label, move |s, _| s.desktop.borrow_mut().toggle(id)).checked(checked)
            .disabled(id == "close-to-tray" && d.tray.as_ref().is_none_or(|tray| tray.host_shown() != Some(true))));
    }
    if let Some(error) = &d.error { out = out.child(text(error.clone()).role("alert").font(TextStyle::new(11.0, 400.0)).color(t.danger).w_full().wrap()); }
    if d.tray.is_none() { out = out.child(text("Close to tray is available once the native system tray is registered.").font(TextStyle::new(10.0, 400.0)).color(t.subtle).w_full().wrap()); }
    out = out.child(crate::session_controls::button(s, "desktop-quit", "Quit ThreadDeck Rust", |s, _| { let _ = s.desktop.borrow().sender.send(Event::Tray(TrayEvent::Menu("quit".into()))); }));
    out
}
pub(crate) fn tray_available(d:&Desktop)->bool {d.tray.as_ref().is_some_and(|tray|tray.host_shown()==Some(true))}
/// Only explicit native preference clicks persist. Paused subordinate controls
/// and unavailable tray integration cannot be toggled through hidden shortcuts.
pub fn change_preference(s:&mut State,id:&str) {
    let mut d=s.desktop.borrow_mut();
    if (id=="close-to-tray"&&!tray_available(&d))||(d.preferences.paused&&["completion","attention","sounds"].contains(&id)){return;}
    d.toggle_preference(id,!s.demo);
}
#[cfg(windows)]
fn toast(alert: &Alert, sounds: bool, sender: mpsc::Sender<Event>, wake: Option<rune::Waker>, verification: bool) -> Result<(), String> {
    use windows::{core::HSTRING, Data::Xml::Dom::XmlDocument, Foundation::TypedEventHandler, UI::Notifications::{ToastNotification, ToastNotificationManager}};
    fn xml(value: &str) -> String { value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;") }
    let document = XmlDocument::new().map_err(|e| e.to_string())?;
    document.LoadXml(&HSTRING::from(format!("<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual>{}</toast>", xml(&alert.title), xml(&alert.body), if sounds { "" } else { "<audio silent=\"true\"/>" }))).map_err(|e| e.to_string())?;
    let toast = ToastNotification::CreateToastNotification(&document).map_err(|e| e.to_string())?; let thread = alert.thread.clone();
    let tag = if verification { "offline-test".into() } else { uuid::Uuid::new_v4().simple().to_string()[..16].to_owned() };
    toast.SetTag(&HSTRING::from(tag)).map_err(|e| e.to_string())?;
    toast.SetGroup(&HSTRING::from(if verification { "verification" } else { "desktop" })).map_err(|e| e.to_string())?;
    let errors = sender.clone(); let error_wake = wake.clone();
    toast.Activated(&TypedEventHandler::new(move |_, _| { let _ = sender.send(Event::Open(thread.clone())); if let Some(wake) = &wake { wake(); } Ok(()) })).map_err(|e| e.to_string())?;
    toast.Failed(&TypedEventHandler::new(move |_, _| { let _ = errors.send(Event::Error("Windows could not display a native notification. Check Windows notification permissions.".into())); if let Some(wake) = &error_wake { wake(); } Ok(()) })).map_err(|e| e.to_string())?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("ThreadDeck.Rust")).and_then(|notifier| notifier.Show(&toast)).map_err(|e| format!("Native notification unavailable (install the Rust shortcut to register its identity): {e}"))
}
#[cfg(not(windows))]
fn toast(_: &Alert, _: bool, _: mpsc::Sender<Event>, _: Option<rune::Waker>, _: bool) -> Result<(), String> { Err("Native Windows notifications are not supported on this platform".into()) }

pub fn native_smoke_test() -> Result<(), String> {
    let (sender, receiver) = mpsc::channel();
    let tray = Tray::new(TraySpec::new("ThreadDeck.Rust.Verification", "ThreadDeck Rust offline verification", TrayIcon::from_png(include_bytes!("../assets/icons/Brand.png")).map_err(|e| e.to_string())?), |_| {}).map_err(|e| e.to_string())?;
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while tray.host_shown() != Some(true) && std::time::Instant::now() < end { std::thread::sleep(std::time::Duration::from_millis(100)); }
    if tray.host_shown() != Some(true) { return Err("Windows did not register the verification tray icon".into()); }
    toast(&Alert { thread: None, title: "ThreadDeck Rust desktop verification".into(), body: "Offline native API test. No agent work started.".into(), kind: Kind::Response }, false, sender, None, true)?;
    std::thread::sleep(std::time::Duration::from_secs(2));
    #[cfg(windows)] {
        use windows::{core::HSTRING, UI::Notifications::ToastNotificationManager};
        let _ = ToastNotificationManager::History().and_then(|history| history.RemoveGroupedTagWithId(&HSTRING::from("offline-test"), &HSTRING::from("verification"), &HSTRING::from("ThreadDeck.Rust")));
    }
    if let Some(Event::Error(error)) = receiver.try_iter().find(|event| matches!(event, Event::Error(_))) { return Err(error); }
    println!("PASS: native tray registered and Windows accepted the silent offline toast; display policy and click navigation require human verification."); Ok(())
}

#[cfg(test)] mod tests {
    use super::*;
    fn snapshot(status: &str, response: u64, health: &str) -> Snapshot { serde_json::from_value(serde_json::json!({"health":health,"attentionAvailable":true,"projects":[{"name":"Fixture","sessions":[{"threadId":"1580548865910898688","title":"Test","status":status,"agentCount":0,"updatedAt":0,"responseAt":response}]}]})).unwrap() }
    #[test] fn notifications_rebase_on_start_reconnect_and_new_threads_and_suppress_focused_reads() {
        let mut model = Model::default(); let id = "1580548865910898688".to_string(); let empty = HashSet::new(); let reads = HashMap::new();
        assert!(model.update(&snapshot("idle", 10, "connected"), &empty, &reads).is_empty());
        assert_eq!(model.update(&snapshot("idle", 11, "connected"), &empty, &reads).len(), 1);
        assert!(model.update(&snapshot("idle", 12, "connected"), &HashSet::from([id.clone()]), &reads).is_empty());
        assert_eq!(model.update(&snapshot("input", 12, "connected"), &empty, &reads)[0].kind, Kind::Attention);
        assert_eq!(model.update(&snapshot("input", 12, "stale"), &empty, &reads).len(), 1);
        assert!(model.update(&snapshot("input", 12, "stale"), &empty, &reads).is_empty());
        assert!(model.update(&snapshot("idle", 20, "connected"), &empty, &reads).is_empty());
        assert!(model.update(&snapshot("idle", 21, "connected"), &empty, &HashMap::from([(id, 30)])).is_empty());
    }
    #[test] fn notification_preferences_roundtrip_and_attention_capability_is_required() {
        let prefs = Preferences { paused: true, sounds: false, close_to_tray: true, ..Default::default() };
        let value = serde_json::to_string(&prefs).unwrap(); assert!(serde_json::from_str::<Preferences>(&value).unwrap() == prefs);
        let mut model = Model::default(); let mut sample = snapshot("idle", 1, "connected"); let viewing = HashSet::new(); let reads = HashMap::new();
        model.update(&sample, &viewing, &reads); sample.projects[0].sessions[0].status = "permission".into(); sample.attention_available = false;
        assert!(model.update(&sample, &viewing, &reads).is_empty());
    }
}
