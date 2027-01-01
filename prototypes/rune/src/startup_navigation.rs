//! Main-window preference only. Resolve the session against fresh inventory;
//! never use a saved value as a history endpoint or a draft key.
use crate::{State, catch_up, identity, open_thread};
use rune::Tx;
use std::{fs, io::Read, path::PathBuf};

#[derive(Default, PartialEq)]
enum Phase {
    #[default]
    Done,
    Waiting,
    Reviewing,
    Missing,
}

#[derive(Default)]
pub struct Navigation {
    path: Option<PathBuf>,
    saved: Option<String>,
    phase: Phase,
}

impl Navigation {
    pub fn load(path: PathBuf) -> Self {
        let saved = fs::File::open(&path).ok()
            .and_then(|file| serde_json::from_reader::<_, String>(file.take(1024)).ok())
            .filter(|id| !id.is_empty() && id.len() <= 256);
        Self { path: Some(path), saved, phase: Phase::Waiting }
    }

    pub fn missing(&self) -> bool { self.phase == Phase::Missing }

    pub fn forget(&mut self, id: &str) {
        if self.saved.as_deref() != Some(id) { return; }
        self.saved = None;
        self.phase = Phase::Done;
        if let Some(path) = &self.path { let _ = fs::remove_file(path); }
    }

    // Retry a missing ID once per new inventory, not on every animation tick.
    pub fn inventory_updated(&mut self) {
        if self.missing() { self.phase = Phase::Waiting; }
    }

    pub fn remember(&mut self, id: &str) {
        self.phase = Phase::Done;
        let Some(path) = &self.path else { return };
        if self.saved.as_deref() == Some(id) || id.is_empty() || id.len() > 256 { return; }
        let Some(parent) = path.parent() else { return };
        let temp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
        let result = fs::create_dir_all(parent)
            .and_then(|_| fs::write(&temp, serde_json::to_vec(id)?))
            .and_then(|_| fs::rename(&temp, path));
        if result.is_ok() { self.saved = Some(id.to_owned()); }
        else { let _ = fs::remove_file(temp); }
    }
}

pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    if s.startup_navigation.phase == Phase::Done || s.detached || s.demo || s.replay_mode { return false; }
    // A late snapshot must never displace a choice made during startup.
    if s.thread.is_some() || s.project_draft.is_some() || s.plugins.visible || s.proposals.visible
        || s.schedules.visible || s.moonlight.is_some() || s.pending_thread.is_some() {
        s.startup_navigation.phase = Phase::Done;
        return false;
    }
    if s.catch_up.tab_open {
        s.startup_navigation.phase = Phase::Reviewing;
        return false;
    }
    if s.startup_navigation.missing() { return false; }
    if !s.chat_header.connected() || s.finder.active || s.choosing_project || s.project_browser.open
        || s.shell.popup.is_some() || s.responsive.drawer || s.projects.iter().all(|p| p.sessions.is_empty()) {
        return false;
    }
    // Defer opening history until the summary closes. A review link instead
    // calls open_thread directly, consuming the restore attempt.
    if s.startup_navigation.phase == Phase::Waiting && catch_up::unseen(s) > 0 {
        s.startup_navigation.phase = Phase::Reviewing;
        catch_up::open(s, tx);
        return true;
    }
    let Some(saved) = &s.startup_navigation.saved else {
        s.startup_navigation.phase = Phase::Done;
        return false;
    };
    let session = s.projects.iter().flat_map(|p| &p.sessions)
        .find(|session| session.id == *saved && session.thread_id.as_deref().is_some_and(identity::valid_id));
    if let Some(session) = session.cloned() {
        open_thread(s, session, tx);
        s.manual_read_allowed = false;
        crate::finder::focus_conversation(s, tx);
        return true;
    }
    let changed = !s.startup_navigation.missing();
    s.startup_navigation.phase = Phase::Missing;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::{Project, Session, Snapshot};

    fn session(id: &str, thread: &str) -> Session {
        Session { id: id.into(), title: id.into(), thread_id: Some(thread.into()), guild_id: None,
            status: "idle".into(), updated_at: 1, response_at: None, agent_count: 0 }
    }

    fn fixture() -> State {
        let mut s = crate::initial();
        s.port = 1; // Never contact the running dashboard.
        s.draft_store = crate::draft_store::Store::new(true);
        s.catch_up = catch_up::CatchUp::new(true);
        s.manual_unread = crate::read_actions::new(true);
        s.projects = vec![Project { id: "100000000000000010".into(), name: "Test".into(), sessions: vec![
            session("ses_other", "100000000000000001"), session("ses_saved", "100000000000000002"),
        ] }];
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        s.chat_header.accept_snapshot(&Snapshot { checked_at: Some(now), last_success_at: Some(now),
            health: Some("connected".into()), attention_available: true, projects: vec![] }, 0.0);
        s.startup_navigation = Navigation { phase: Phase::Waiting, saved: Some("ses_saved".into()), path: None };
        s
    }

    #[test]
    fn primary_selection_survives_restart_and_detached_windows_do_not_replace_it() {
        let path = std::env::temp_dir().join(format!("rune-session-{}.json", uuid::Uuid::new_v4()));
        let mut s = fixture();
        s.startup_navigation = Navigation::load(path.clone());
        let mut tx = Tx::default();
        assert!(!poll(&mut s, &mut tx));
        assert!(s.thread.is_none());
        let sessions = s.projects[0].sessions.clone();
        open_thread(&mut s, sessions[1].clone(), &mut tx);
        s.detached = true;
        open_thread(&mut s, sessions[0].clone(), &mut tx);

        let mut restarted = fixture();
        restarted.startup_navigation = Navigation::load(path.clone());
        assert!(poll(&mut restarted, &mut tx));
        assert_eq!(restarted.thread, sessions[1].thread_id);
        assert!(!restarted.manual_read_allowed);
        assert!(!poll(&mut restarted, &mut tx));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn review_has_priority_and_close_resumes_the_saved_thread() {
        let mut s = fixture();
        let mut tx = Tx::default();
        s.projects[0].sessions[0].response_at = Some(20);
        assert!(poll(&mut s, &mut tx));
        assert!(s.catch_up.visible && s.thread.is_none());
        assert!(!poll(&mut s, &mut tx));
        catch_up::leave(&mut s, &mut tx);
        s.catch_up.tab_open = false;
        assert!(poll(&mut s, &mut tx));
        assert_eq!(s.thread, s.projects[0].sessions[1].thread_id);
    }

    #[test]
    fn incomplete_inventory_retries_without_stealing_navigation() {
        let mut s = fixture();
        let mut tx = Tx::default();
        let saved = s.projects[0].sessions.pop().unwrap();
        let other = s.projects[0].sessions.pop().unwrap();
        assert!(!poll(&mut s, &mut tx));
        assert!(!s.startup_navigation.missing());
        s.projects[0].sessions.push(other);
        assert!(poll(&mut s, &mut tx));
        assert!(s.startup_navigation.missing());
        s.finder.active = true;
        s.projects[0].sessions.push(saved.clone());
        s.startup_navigation.inventory_updated();
        assert!(!poll(&mut s, &mut tx));
        s.finder.active = false;
        assert!(poll(&mut s, &mut tx));
        assert_eq!(s.thread, saved.thread_id);

        let mut s = fixture();
        s.chat_header.invalidate();
        assert!(!poll(&mut s, &mut tx));
        s.project_draft = Some("project:100000000000000010".into());
        assert!(!poll(&mut s, &mut tx));
        assert!(s.startup_navigation.phase == Phase::Done);
    }
}
