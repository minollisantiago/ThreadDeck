//! Conversation metadata and the thread actions shared by header and sidebar.
use crate::{State, appearance, client::{Session, Snapshot}, identity::valid_id, shell};
use rune::{El, TextStyle, Tx, col, el, row, text};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Default, PartialEq, Debug)]
pub enum CopyState { #[default] Idle, Pending, Copied, Failed(String) }
pub struct Context { project: String, session: Session }
#[derive(Default)]
pub struct Header {
    pub last_success_at: Option<u64>,
    selection: Option<Context>, pub copy: CopyState, pub open_error: Option<String>,
    clear_at: Option<f64>, verified_until: Option<f64>,
}
impl Header {
    pub fn connected(&self) -> bool { self.verified_until.is_some() }
    pub fn invalidate(&mut self) { self.verified_until = None; }
    pub fn accept_snapshot(&mut self, snapshot: &Snapshot, now: f64) {
        self.last_success_at = snapshot.last_success_at;
        let wall = SystemTime::now().duration_since(UNIX_EPOCH).map_or(u64::MAX, |d| d.as_millis() as u64);
        self.verified_until = fresh_for(snapshot.health.as_deref(), snapshot.last_success_at, wall).map(|remaining| now + remaining);
    }
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if let Some(deadline) = self.verified_until {
            if now >= deadline { self.verified_until = None; changed = true; }
            else { tx.wake_after(Duration::from_secs_f64((deadline - now).max(0.01))); }
        }
        if self.copy == CopyState::Copied {
            let deadline = *self.clear_at.get_or_insert(now + 1.8);
            if now >= deadline { self.copy = CopyState::Idle; self.clear_at = None; changed = true; }
            else { tx.wake_after(Duration::from_secs_f64((deadline - now).max(0.01))); }
        }
        changed
    }
    fn finish_copy(&mut self, requested: u64, current: u64, result: Result<(), String>) {
        if requested != current { return; }
        self.clear_at = None;
        self.copy = match result { Ok(()) => CopyState::Copied, Err(error) => CopyState::Failed(format!("Could not copy the conversation link: {error}")) };
    }
}
// Same 75 s freshness window as shared/update-timing.ts.
fn fresh_for(health: Option<&str>, last_success: Option<u64>, wall: u64) -> Option<f64> {
    if health != Some("connected") { return None; }
    let age = wall.saturating_sub(last_success?);
    (age < 75_000).then(|| (75_000 - age) as f64 / 1000.0)
}
pub fn discord_link(session: &Session) -> Option<String> {
    let (Some(guild), Some(thread)) = (&session.guild_id, &session.thread_id) else { return None; };
    (valid_id(guild) && valid_id(thread)).then(|| format!("https://discord.com/channels/{guild}/{thread}"))
}
pub fn select(s: &mut State, session: &Session) {
    let inventory = s.projects.iter().find_map(|p| p.sessions.iter()
        .find(|item| item.thread_id == session.thread_id).map(|item| (p.name.clone(), item.clone())));
    let (project, selected) = inventory.unwrap_or_else(|| (
        s.projects.get(s.project).map_or("Conversation".into(), |p| p.name.clone()), session.clone()));
    s.chat_header.selection = Some(Context { project, session: selected });
    s.chat_header.copy = CopyState::Idle; s.chat_header.clear_at = None; s.chat_header.open_error = None;
}
fn context(s: &State) -> Option<(&str, &Session, bool)> {
    let thread = s.thread.as_deref()?;
    if let Some((p, session)) = s.projects.iter().find_map(|p| p.sessions.iter()
        .find(|item| item.thread_id.as_deref() == Some(thread)).map(|item| (p, item))) {
        return Some((&p.name, session, s.chat_header.verified_until.is_some()));
    }
    s.chat_header.selection.as_ref().filter(|c| c.session.thread_id.as_deref() == Some(thread))
        .map(|c| (c.project.as_str(), &c.session, false))
}
pub fn working(s: &State) -> bool {
    !s.transcript_stale && context(s).is_some_and(|(_, session, verified)| verified && session.status == "working")
}
pub fn discord_url(s: &State) -> Option<String> { context(s).and_then(|(_, session, _)| discord_link(session)) }
pub fn selected_session(s: &State) -> Option<Session> { context(s).map(|(_, session, _)| session.clone()) }
pub fn selected_title(s: &State) -> Option<&str> { context(s).map(|(_, session, _)| session.title.as_str()) }
fn status_label(state: &str, verified: bool) -> (&'static str, &'static str) {
    if !verified { return ("Unknown", "unknown"); }
    match state {
        "working" => ("Working", "working"), "idle" => ("Idle", "idle"),
        "input" => ("Input requested", "input"), "permission" => ("Permission needed", "permission"),
        "error" => ("Error", "error"), _ => ("Unknown", "unknown"),
    }
}
pub struct Action {
    pub menu_id: &'static str, key: &'static str, pub label: &'static str, icon: &'static str,
    pub enabled: bool, checked: Option<bool>, pub run: fn(&mut State, &Session, &mut Tx),
}
impl Action {
    fn new(menu_id: &'static str, key: &'static str, label: &'static str, icon: &'static str, run: fn(&mut State, &Session, &mut Tx)) -> Self {
        Self { menu_id, key, label, icon, enabled: true, checked: None, run }
    }
    fn enabled(mut self, enabled: bool) -> Self { self.enabled = enabled; self }
    fn checked(mut self, checked: bool) -> Self { self.checked = Some(checked); self }
}

pub fn actions(s: &State, session: &Session) -> Vec<Action> {
    let Some(id) = session.thread_id.as_deref() else { return Vec::new(); };
    let unread = crate::catch_up::unread(s, session);
    let saved = crate::later::contains(s, id);
    let pinned = s.pins.ids.contains(id);
    let linked = discord_link(session).is_some();
    let mut items = Vec::with_capacity(10);
    items.push(Action::new("mark-read", "mark-read", "Mark as read", "CheckCheck", |s, session, _| crate::read_actions::mark(s, session, false)).enabled(unread));
    items.push(Action::new("mark-unread", "mark-unread", "Mark as unread", "Mail", |s, session, _| crate::read_actions::mark(s, session, true)).enabled(!unread));
    items.push(Action::new("later", "save-later", if saved { "Remove from Later" } else { "Save for later" }, "Bookmark", |s, session, _| {
        if let Some(id) = &session.thread_id { crate::later::toggle(s, id); }
    }).checked(saved));
    if linked {
        items.push(Action::new("copy-session-link", "copy-session-link", "Copy session link", "Link", copy_link)
            .enabled(s.thread != session.thread_id || s.chat_header.copy != CopyState::Pending));
    }
    items.push(Action::new("pin-session", "pin-session", if pinned { "Unpin from Active" } else { "Pin to Active" }, "Pin", |s, session, tx| {
        if s.thread == session.thread_id { crate::pins::toggle(s, tx); }
        else if let Some(id) = &session.thread_id { crate::pins::toggle_for(s, id, tx); }
    }).checked(pinned));
    if linked { items.push(Action::new("discord", "open-thread-discord", "Open in Discord", "ExternalLink", open_discord)); }
    if !s.demo { items.push(Action::new("new-window", "detach-session", "Open thread in a separate window", "AppWindow", |s, session, _| crate::detach(s, session.clone()))); }
    let linked_session = crate::rename::available_for(s, session);
    if linked_session { items.push(Action::new("rename-session", "rename-session", "Rename…", "Pencil", crate::rename::open)); }
    items.push(Action::new("find-conversation", "find-conversation", "Find in conversation · Ctrl+F", "Search", |s, session, tx| {
        if s.thread != session.thread_id || crate::responsive::is_open(s) || s.catch_up.visible || s.finder.active {
            crate::open_thread(s, session.clone(), tx);
            s.navigation.open = true;
        } else { s.navigation.open = !s.navigation.open; }
        if s.navigation.open { tx.focus("message-find", true); }
    }));
    if linked_session {
        items.push(Action::new("delete-thread", "delete-thread", "Delete thread…", "Trash2", crate::retention::removal::open));
    }
    items
}

fn copy_link(s: &mut State, session: &Session, tx: &mut Tx) {
    let Some(link) = discord_link(session) else { return; };
    if s.thread != session.thread_id {
        tx.copy_then(link, |s: &mut State, result, _| {
            if let Err(error) = result { s.shell.error = Some(format!("Could not copy the conversation link: {error}")); }
        });
        return;
    }
    if s.chat_header.copy == CopyState::Pending { return; }
    s.chat_header.copy = CopyState::Pending;
    let generation = s.generation;
    tx.copy_then(link, move |s: &mut State, result, _| {
        s.chat_header.finish_copy(generation, s.generation, result.map_err(|e| e.to_string()));
    });
}

fn open_discord(s: &mut State, session: &Session, tx: &mut Tx) {
    let Some(link) = discord_link(session) else { return; };
    if s.thread != session.thread_id {
        if let Err(error) = tx.open_url_redacted(&link) { s.shell.error = Some(error.to_string()); }
        return;
    }
    s.chat_header.open_error = None;
    let generation = s.generation;
    if let Err(error) = tx.open_url_then(&link, move |s: &mut State, result, _| {
        if generation == s.generation { s.chat_header.open_error = result.err().map(|e| format!("Could not open Discord: {e}")); }
    }) { s.chat_header.open_error = Some(format!("Could not open Discord: {error}")); }
}

fn action(s: &State, key: &str, label: &str, icon: &str, callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    let glyph = match icon {
        "Trash2" => crate::inline_audio::icon("Trash2", 15.0, t.danger),
        "Mail" => rune::icon(&rune::Icon { name: "Mail", view: 24.0, body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="2"/><path d="M2 6l10 7 10-7"/></g>"# }, 15.0).color(t.muted).a11y_hidden(),
        "Bookmark" => rune::icon(&rune::Icon { name: "Bookmark", view: 24.0, body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="M5 21V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16l-7-4z"/>"# }, 15.0).color(t.muted).a11y_hidden(),
        _ => shell::icon(s, icon, 15.0, t.muted),
    };
    let width = if s.responsive.width < 440.0 { ((s.responsive.width - 40.0) / 10.0).clamp(28.0, 36.0) } else { 36.0 };
    el().key(key).role("button").label(label).help(label).focusable(true).size(width, 36.0).min_w(width).min_h(36.0).radius(8.0).center()
        .hover_fill(t.row).focus_ring(2.0, 3.0, t.ink).child(glyph).on_press(callback)
}
pub fn view(s: &State) -> El {
    let t = s.preferences.theme();
    let current = context(s).filter(|_| !s.replay_mode);
    let draft_project = s.project_draft.as_deref().and_then(|key| key.strip_prefix("project:")).and_then(|id| s.projects.iter().find(|p| p.id == id));
    let project = current.map_or(if s.replay_mode { "Streaming replay" } else { draft_project.map_or("ThreadDeck", |p| p.name.as_str()) }, |c| c.0);
    let title = current.map_or(s.title.as_str(), |c| c.1.title.as_str());
    let small=crate::responsive::small(s);
    // The native header also reserves space for history and in-thread search.
    let stacked = s.responsive.width <= crate::responsive::MOBILE_MAX || (!s.detached && s.responsive.width < 850.0);
    let navigation = || row().gap(2.0).min_w(74.0)
            .child(action(s, "navigate-back", "Back · Alt+Left", "ArrowLeft", |s, tx| crate::route_history::go(s, false, tx)).disabled(!s.routes.can_back()))
            .child(action(s, "navigate-forward", "Forward · Alt+Right", "ArrowRight", |s, tx| crate::route_history::go(s, true, tx)).disabled(!s.routes.can_forward()));
    let mut heading = col().grow(1.0).min_w(0.0).gap(6.0)
            .child(row().w_full().gap(7.0).center_y()
                .child(el().size(24.0, 24.0).radius(7.0).fill(appearance::mix(t.accent, t.surface, 0.09)).center()
                    .child(text("#").font(TextStyle::new(14.0, 400.0)).color(t.ink)).a11y_hidden())
                .child(text(project).key("chat-project").help_when_truncated(project).font(TextStyle::new(if small{11.0}else{12.0}, 550.0).lh(if small{15.5}else{17.05})).color(t.subtle).grow(1.0).min_w(0.0).truncate()));
    let tabbed = s.catch_up.tab_open && !crate::attachments::is_document_preview(s);
    let with_tabs = |top: El| col().w_full().px(if small {12.0} else {24.0}).pt(if small {10.0} else {14.0})
        .border_sides([0.0,0.0,1.0,0.0], t.rule).child(top).child(crate::catch_up::tabs(s));
    if tabbed && s.catch_up.visible {
        return with_tabs(if s.draft_key().is_some() { row().w_full().child(heading) } else { el() });
    }
    if !tabbed {
        heading = heading.child(text(title).key("chat-title").help_when_truncated(title).font(TextStyle::new(if small{15.0}else{17.0}, 700.0).lh(if small{20.15}else{21.7}).tracking(-0.3)).color(t.text).w_full().truncate());
    }
    let mut top = if stacked {
        row().w_full().gap(8.0).center_y().child(heading)
    } else {
        row().gap(12.0).center_y().child(navigation()).child(heading)
    };
    if let Some((_, session, verified)) = current.filter(|(_, session, verified)| !verified || session.status != "idle") {
        let (label, state) = status_label(&session.status, verified);
        let (ink, fill) = s.preferences.badge(state);
        let status = row().key("chat-thread-status").role("status").label(format!("Thread status: {label}"))
            .min_w(label.len() as f32 * 6.0 + if small {21.0} else {25.0})
            .help(if verified { label } else { "Status unavailable: waiting for fresh backend metadata" })
            .gap(5.0).center_y().px(if small {6.0} else {8.0}).py(4.0).radius(10.0).fill(fill)
            .child(el().size(4.0, 4.0).radius(2.0).fill(ink).a11y_hidden())
            .child(text(label).font(TextStyle::new(11.0, 500.0).lh(15.5)).color(ink));
        top = top.child(status);
    }
    let mut header = if stacked { col().gap(8.0).child(top.child(navigation())) } else { top };
    header = header.key("chat-header").label("Conversation header").w_full().px(if small{12.0}else{24.0}).py(if small{14.0}else{18.0})
        .border_sides([0.0, 0.0, 1.0, 0.0], t.rule);
    if let Some((_, session, _)) = current {
        let mut controls = row().key("chat-session-actions").gap(if s.responsive.width < 440.0 { 0.0 } else { 4.0 }).center_y();
        for item in actions(s, session) {
            let copied = item.key == "copy-session-link" && s.chat_header.copy == CopyState::Copied;
            let (label, icon) = if copied { ("Session link copied", "Check") } else { (item.label, item.icon) };
            let mut button = action(s, item.key, label, icon, move |s, tx| {
                if let Some(session) = selected_session(s) { (item.run)(s, &session, tx); }
            }).disabled(!item.enabled);
            if let Some(checked) = item.checked {
                button = button.checked(checked).fill(if checked { appearance::mix(t.accent, t.surface, 0.12) } else { t.surface });
            }
            controls = controls.child(button);
        }
        header = header.child(if stacked { controls.w_full().justify_end() } else { controls });
    }
    if tabbed {
        header = with_tabs(header.padding(0.0).border(0.0, t.rule));
    }
    let mut out = col().w_full().child(header);
    if let Some(error) = &s.pins.error { out = out.child(text(error.clone()).key("pin-error").role("alert").font(TextStyle::new(11.0, 400.0)).color(t.danger).px(24.0).w_full().wrap()); }
    if s.chat_header.copy == CopyState::Copied {
        out = out.child(text("Session link copied").key("session-copy-status").role("status").font(TextStyle::new(10.0, 400.0)).color(t.muted).px(24.0));
    }
    let error = match &s.chat_header.copy { CopyState::Failed(e) => Some(e), _ => s.chat_header.open_error.as_ref() };
    if let Some(error) = error { out = out.child(text(error.clone()).key("chat-header-error").role("alert").font(TextStyle::new(11.0, 400.0)).color(t.danger).w_full().wrap().px(24.0).py(6.0)); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn session(guild: Option<&str>, thread: &str) -> Session {
        Session { id: String::new(), title: "Fixture".into(), guild_id: guild.map(str::to_owned), thread_id: Some(thread.into()), status: "idle".into(), updated_at: 0, response_at: None, agent_count: 0 }
    }
    #[test] fn links_require_real_guild_and_thread_ids() {
        assert_eq!(discord_link(&session(Some("100000000000000999"), "1580548865910898688")).as_deref(), Some("https://discord.com/channels/100000000000000999/1580548865910898688"));
        assert!(discord_link(&session(None, "1580548865910898688")).is_none());
        assert!(discord_link(&session(Some("../other"), "1580548865910898688")).is_none());
        assert!(discord_link(&session(Some("100000000000000999"), "../../other")).is_none());
    }
    #[test] fn long_status_and_all_actions_fit_the_electron_header_breakpoints() {
        for width in [320.0, 400.0, 430.0, 600.0, 601.0, 760.0, 761.0, 850.0, 1440.0] {
            for detached in [false, true] {
                let mut s = crate::initial();
                s.demo = false; s.replay_mode = false; s.detached = detached;
                s.responsive.width = width;
                s.chat_header.verified_until = Some(60.0);
                let mut item = session(Some("100000000000000999"), "1580548865910898688");
                item.id = "fixture".into(); item.title = "Long conversation title ".repeat(12);
                item.status = "permission".into(); s.thread = item.thread_id.clone();
                s.projects = vec![crate::client::Project { id: "fixture".into(), name: "Long project ".repeat(10), sessions: vec![item] }];
                let pane = if detached { width } else if width <= 760.0 { width - 16.0 } else { width - 102.0 };
                let mut rt = rune::Runtime::new(s, |s, _| col().w_full().h_full().child(view(s)), (pane, 400.0), rune::Env::new(true, 1.0));
                rt.frame(0.0);
                let rect = |key: &str| rt.presented(key).unwrap().0;
                let header = rect("chat-header");
                let stacked = width <= 760.0 || (!detached && width < 850.0);
                let expected = if width <= 600.0 { 123.15 } else if stacked { 132.7 } else { 88.7 };
                assert!((header[3] - expected).abs() < 1.1, "{width}: {header:?}");
                let title = rect("chat-title"); let status = rect("chat-thread-status");
                assert!(title[2] > 60.0 && status[2] >= 123.0, "{width}: {title:?} {status:?}");
                assert!(status[0] >= title[0] + title[2]);
                let mut edge = if stacked { 0.0 } else { status[0] + status[2] };
                for key in ["mark-read", "mark-unread", "save-later", "copy-session-link", "pin-session", "open-thread-discord", "detach-session", "rename-session", "find-conversation", "delete-thread"] {
                    let r = rect(key);
                    assert_eq!(r[1] > title[1] + title[3], stacked);
                    assert!(r[0] + 0.01 >= edge && r[2] >= if width == 320.0 { 28.0 } else { 30.0 } && r[0] + r[2] <= pane, "{width}: {key} {r:?}");
                    edge = r[0] + r[2];
                }
            }
        }
    }
    #[test] fn status_is_never_inferred_from_http_polling_activity() {
        assert_eq!(status_label("working", true), ("Working", "working"));
        assert_eq!(status_label("permission", true), ("Permission needed", "permission"));
        assert_eq!(status_label("idle", false), ("Unknown", "unknown"));
        assert_eq!(status_label("unexpected", true), ("Unknown", "unknown"));
    }
    #[test] fn stale_and_disconnected_snapshots_do_not_verify_status() {
        assert_eq!(fresh_for(Some("connected"), Some(100_000), 110_000), Some(65.0));
        assert_eq!(fresh_for(Some("connected"), Some(100_000), 180_000), None);
        assert_eq!(fresh_for(Some("stale"), Some(100_000), 110_000), None);
        assert_eq!(fresh_for(None, None, 110_000), None);
    }
    #[test] fn clipboard_results_cannot_leak_across_thread_switches() {
        let mut h = Header::default(); h.finish_copy(1, 2, Ok(()));
        assert_eq!(h.copy, CopyState::Idle);
        h.finish_copy(2, 2, Err("clipboard unavailable".into()));
        assert!(matches!(h.copy, CopyState::Failed(_)));
        h.finish_copy(2, 2, Ok(())); assert_eq!(h.copy, CopyState::Copied);
    }
}
