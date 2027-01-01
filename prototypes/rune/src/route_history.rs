//! Window-local navigation only. Never stores drafts or submits backend actions.
use crate::{State, client::Session, finder::Mode};
use rune::{TextEdit, Tx};

#[derive(Clone)]
struct Place {
    session: Option<Session>, project_draft: Option<String>, project: usize, search: bool, mode: Mode,
    query: String, selected: usize, find: Option<String>,
}
#[derive(Default)]
pub struct History { back: Vec<Place>, forward: Vec<Place>, restoring: bool }
impl History {
    pub fn can_back(&self) -> bool { !self.back.is_empty() }
    pub fn can_forward(&self) -> bool { !self.forward.is_empty() }
}
fn capture(s: &State) -> Place {
    Place { session: s.thread.as_ref().map(|id| s.projects.iter().flat_map(|p| &p.sessions)
        .find(|session| session.thread_id.as_ref() == Some(id)).cloned().or_else(|| crate::chat_header::selected_session(s)).unwrap_or_else(|| Session {
            id: String::new(),
            title: s.title.clone(), thread_id: Some(id.clone()), guild_id: None,
            status: "idle".into(), updated_at: 0, response_at: None, agent_count: 0,
        })), project_draft: s.project_draft.clone(), project: s.project, search: s.finder.active, mode: s.finder.mode,
        query: s.finder.query.text.clone(), selected: s.finder.selected,
        find: s.navigation.open.then(|| s.navigation.query.text.clone()) }
}
fn push(stack: &mut Vec<Place>, place: Place) {
    stack.push(place); if stack.len() > 64 { stack.remove(0); }
}
pub fn checkpoint(s: &mut State) {
    if s.routes.restoring || s.replay_mode { return; }
    let place = capture(s); push(&mut s.routes.back, place); s.routes.forward.clear();
}
fn clear_conversation(s: &mut State, tx: &mut Tx) {
    crate::reading::leave(s, tx); s.thread = None; s.project_draft = None; s.messages.clear(); s.cursor.clear();
    s.generation += 1; s.busy = false; s.loading_older = false; s.before = None;
    s.navigation = Default::default(); s.preview.close(); s.composer.expanded = false;
    s.controls.stop_thread = None; s.models.open = false; s.commands.open = false;
    s.unread = Default::default();
    s.title = "Threads".into();
}
pub fn removed(s: &mut State, id: &str, thread: &str, tx: &mut Tx) {
    for stack in [&mut s.routes.back, &mut s.routes.forward] {
        stack.retain(|place| place.session.as_ref().is_none_or(|x| x.id != id && x.thread_id.as_deref() != Some(thread)));
    }
    s.startup_navigation.forget(id);
    if s.thread.as_deref() == Some(thread) {
        clear_conversation(s, tx);
        s.history_error = None; s.older_error = None;
        if s.detached { tx.set_title("ThreadDeck Rust"); }
    }
}
pub fn go(s: &mut State, forward: bool, tx: &mut Tx) {
    let place = if forward { s.routes.forward.pop() } else { s.routes.back.pop() };
    let Some(place) = place else { return; };
    let current = capture(s);
    push(if forward { &mut s.routes.back } else { &mut s.routes.forward }, current);
    s.routes.restoring = true;
    if let Some(id) = place.project_draft.as_deref().and_then(|key| key.strip_prefix("project:")) { crate::project_create::open(s, id, tx); }
    else if let Some(session) = place.session { crate::open_thread(s, session, tx); }
    else if s.thread.is_some() || s.project_draft.is_some() {
        clear_conversation(s, tx);
        s.catch_up.visible = false;
    }
    if place.project_draft.is_none() { s.project = place.project.min(s.projects.len().saturating_sub(1)); }
    s.navigation = Default::default();
    s.finder.active = place.search; s.finder.mode = place.mode;
    s.finder.query = TextEdit::new(place.query); s.finder.rank(); s.finder.selected = place.selected;
    if place.search {
        if place.mode == Mode::History { s.search.invalidate(); }
        tx.focus("thread-search", true);
    } else {
        s.finder.clear();
        if let Some(query) = place.find { s.navigation.start(&query); }
        if let Some(thread) = s.draft_key() { tx.focus(format!("composer-{thread}"), true); }
    }
    s.routes.restoring = false;
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn receipt_identity_survives_history_before_inventory_catches_up() {
        let mut s = crate::initial(); s.projects.clear(); s.thread = Some("1580548865910898689".into());
        let selected = Session { id: "ses_created_fixture".into(), title: "Created".into(), thread_id: s.thread.clone(), guild_id: None, status: "working".into(), updated_at: 0, response_at: None, agent_count: 1 };
        crate::chat_header::select(&mut s, &selected);
        assert_eq!(capture(&s).session.unwrap().id, "ses_created_fixture");
    }
    #[test] fn history_is_bounded_and_new_navigation_clears_forward() {
        let mut s = crate::initial(); s.replay_mode = false;
        for _ in 0..80 { checkpoint(&mut s); }
        assert_eq!(s.routes.back.len(), 64);
        s.routes.forward.push(capture(&s)); checkpoint(&mut s);
        assert!(!s.routes.can_forward()); assert!(s.routes.can_back());
    }
    #[test] fn search_snapshot_keeps_mode_query_and_selection_without_draft_data() {
        let mut s = crate::initial(); s.finder.active = true; s.finder.mode = Mode::History;
        s.finder.query = TextEdit::new("quiet lagoon"); s.finder.selected = 3;
        let place = capture(&s); assert!(place.search); assert!(place.mode == Mode::History);
        assert_eq!(place.query, "quiet lagoon"); assert_eq!(place.selected, 3);
    }
    #[test] fn native_buttons_restore_search_and_forward_thread_without_replaying_drafts() {
        use rune::{Env, Runtime, col, el, text};
        let mut s = crate::initial(); s.demo = true; s.replay_mode = false;
        s.thread = Some("1580548865910898688".into()); s.title = "First".into();
        let mut rt = Runtime::new(s, |_, _| col().w_full().h_full()
            .child(el().key("search").role("button").label("Search").focusable(true).size(40.0, 40.0).child(text("Search")).on_press(|s: &mut State, tx: &mut Tx| {
                crate::history_search::activate(s, tx); s.finder.query = TextEdit::new("quiet lagoon");
            }))
            .child(el().key("open").role("button").label("Open").focusable(true).size(40.0, 40.0).child(text("Open")).on_press(|s: &mut State, tx: &mut Tx| {
                crate::open_thread(s, Session { id: String::new(), title: "Second".into(), thread_id: Some("1580548865910898689".into()),
                    guild_id: None, status: "idle".into(), updated_at: 0, response_at: None, agent_count: 0 }, tx);
                s.replay_mode = false; s.finder.clear();
            }))
            .child(el().key("back").role("button").label("Back").focusable(true).size(40.0, 40.0).child(text("Back")).on_press(|s: &mut State, tx: &mut Tx| go(s, false, tx)))
            .child(el().key("forward").role("button").label("Forward").focusable(true).size(40.0, 40.0).child(text("Forward")).on_press(|s: &mut State, tx: &mut Tx| go(s, true, tx))),
            (400.0, 400.0), Env::new(true, 1.0));
        fn click(rt: &mut Runtime<State>, key: &str) { rt.frame(0.016); let (x, y) = rt.find(key).unwrap(); rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(0.016); }
        click(&mut rt, "search"); assert!(rt.state.finder.active); click(&mut rt, "open");
        assert_eq!(rt.state.thread.as_deref(), Some("1580548865910898689"));
        click(&mut rt, "back");
        assert_eq!(rt.state.thread.as_deref(), Some("1580548865910898688"));
        assert!(rt.state.finder.active); assert_eq!(rt.state.finder.query.text, "quiet lagoon");
        click(&mut rt, "forward");
        assert_eq!(rt.state.thread.as_deref(), Some("1580548865910898689"));
        assert!(!rt.state.finder.active); assert_eq!(rt.state.composer.outgoing.len(), 0);
    }
}
