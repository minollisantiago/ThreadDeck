//! A project draft is not a Discord thread. Only a submitted receipt supplies
//! the real thread/session identity. Merely opening this editor is read-only.
use crate::{State, client::Session};
use rune::{El, Tx, col, el, text, TextStyle, ScrollSpec};

pub fn open(s: &mut State, id: &str, tx: &mut Tx) {
    if s.demo || !crate::identity::valid_id(id) { return; }
    let Some(index) = s.projects.iter().position(|p| p.id == id) else { return; };
    s.choosing_project = false;
    s.schedules.visible = false;
    s.proposals.visible = false;
    s.plugins.visible = false;
    crate::route_history::checkpoint(s); crate::reading::leave(s, tx);
    let key = format!("project:{id}");
    if !s.composer.drafts.contains_key(&key) { let draft = s.draft_store.load(&key); s.composer.drafts.insert(key.clone(), draft); }
    s.project = index; s.thread = None; s.project_draft = Some(key.clone());
    s.generation += 1; s.busy = false; s.messages.clear(); s.cursor.clear();
    s.before = None; s.loading_older = false; s.older_error = None; s.history_error = None;
    s.navigation = Default::default(); s.unread = crate::unread::Unread::default();
    s.replay_mode = false; s.replay.running = false; s.away = false;
    s.composer.expanded = false; s.composer.editor_anchor = None; s.composer.editor_prefix = None;
    s.commands.open = false; s.models.open = false; s.preview.close(); s.finder.clear();
    s.catch_up.visible = false; s.catch_up.tab_open = false;
    s.title = "New conversation".into();
    if s.detached { tx.set_title("New conversation · ThreadDeck Rust"); }
    tx.focus(format!("composer-{key}"), true);
}
pub fn choose(s: &mut State, tx: &mut Tx) { if !s.demo { s.choosing_project = true; tx.focus("cancel-project-create", true); } }
pub fn modal(s: &State) -> El {
    if !s.choosing_project { return el(); } let t = s.preferences.theme();
    let mut list = col().w_full().max_h(360.0).scroll(ScrollSpec::default()).gap(6.0);
    for project in s.projects.iter().filter(|p| crate::identity::valid_id(&p.id)) {
        let id = project.id.clone();
        list = list.child(crate::session_controls::button(s, &format!("create-in-{id}"), &format!("New conversation in {}", project.name), move |s, tx| open(s, &id, tx)));
    }
    el().key("project-create-dialog").role("dialog").label("New conversation · choose a registered project").absolute(0.0, 0.0).w_full().h_full().padding(28.0).center().fill(crate::appearance::hex("#000000").alpha(0.65))
        .focus_return("new-conversation").modal_tx(true, |s: &mut State, _: &mut Tx| s.choosing_project = false)
        .child(col().w_full().max_w(480.0).padding(24.0).gap(16.0).radius(14.0).fill(t.surface).border(1.0, t.rule)
            .child(text("New conversation").font(TextStyle::new(16.0, 500.0)).color(t.text))
            .child(text("Choose a registered project. Nothing is sent until your first Send or Queue. Ctrl+Shift+N opens a draft in the current project.").font(TextStyle::new(12.0, 400.0)).color(t.subtle).w_full().wrap())
            .child(list).child(crate::session_controls::button(s, "cancel-project-create", "Cancel", |s, _| s.choosing_project = false)))
}
pub fn current(s: &mut State, tx: &mut Tx) {
    let id = s.project_draft.as_deref().and_then(|key| key.strip_prefix("project:")).map(str::to_owned)
        .or_else(|| s.projects.iter().find(|p| p.sessions.iter().any(|session| session.thread_id == s.thread && s.thread.is_some())).map(|p| p.id.clone()))
        .or_else(|| s.projects.get(s.project).map(|p| p.id.clone()));
    if let Some(id) = id { open(s, &id, tx); }
}
pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    if s.plugins.visible || s.proposals.visible || s.schedules.visible || s.choosing_project || s.project_browser.open || s.rename.open || s.preview.open || s.shell.popup.is_some() || s.replay_mode { return false; }
    let Some(key) = s.project_draft.as_ref() else { return false; };
    let Some(item) = s.composer.outgoing.iter().find(|o| &o.thread == key && o.state == "submitted").cloned() else { return false; };
    let (Some(thread), Some(session)) = (item.created_thread.clone(), item.created_session.clone()) else { return false; };
    let Some(index) = key.strip_prefix("project:").and_then(|id| s.projects.iter().position(|p| p.id == id)) else { return false; };
    let selected = Session { id: session, thread_id: Some(thread.clone()), title: item.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect(), guild_id: s.projects[index].sessions.iter().find_map(|session| session.guild_id.clone()), status: "working".into(), updated_at: 0, response_at: None, agent_count: 1 };
    // Receipt metadata is authoritative; inventory may not include creation yet.
    s.project = index; crate::open_thread(s, selected, tx); crate::refresh(s);
    s.composer.acknowledge_creation(&item.id);
    tx.focus(format!("composer-{thread}"), true); true
}
pub fn welcome(s: &State) -> El {
    let t = s.preferences.theme();
    let name = s.project_draft.as_deref().and_then(|key| key.strip_prefix("project:")).and_then(|id| s.projects.iter().find(|p| p.id == id)).map_or("this project", |p| p.name.as_str());
    let mut view = col().key("project-create-welcome").w_full().min_h(220.0).center().gap(12.0)
        .child(text("Start a conversation").font(TextStyle::new(16.0, 500.0)).color(t.text))
        .child(text(format!("Your first Send or Queue creates a linked Kimaki session and Discord thread in {name}. Opening a draft sends nothing.")).font(TextStyle::new(12.0, 400.0)).color(t.subtle).w_full().wrap());
    if s.composer_stale() { view = view.child(crate::session_controls::button(s, "reconnect-project-create", "Refresh project connection", |s, _| { crate::refresh(s); crate::session_controls::refresh(s); })); }
    view
}
