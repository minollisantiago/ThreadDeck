use crate::{State, client::Project, open_thread};
use rune::{Key, KeyEvent, TextEdit, Tx};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Titles, History }

struct Entry {
    project: usize,
    session: usize,
    title: String,
    project_name: String,
    updated_at: u64,
}

pub struct Hit { pub project: usize, pub session: usize }

pub struct Finder {
    pub query: TextEdit,
    pub active: bool,
    pub hits: Vec<Hit>,
    pub selected: usize,
    pub total: usize,
    pub mode: Mode,
    entries: Vec<Entry>,
    pub space_prefix: Option<std::time::Instant>,
    return_focus: Option<String>,
}

impl Finder {
    pub fn new() -> Self {
        Self { query: TextEdit::new(""), active: false, hits: vec![], selected: 0,
            total: 0, mode: Mode::Titles, entries: vec![], space_prefix:None,return_focus:None }
    }

    pub fn reindex(&mut self, projects: &[Project]) {
        self.entries = projects.iter().enumerate().flat_map(|(p, project)| {
            project.sessions.iter().enumerate().filter(|(_, session)| session.thread_id.is_some())
                .map(move |(s, session)| Entry { project: p, session: s, title: session.title.to_lowercase(),
                    project_name: project.name.to_lowercase(), updated_at: session.updated_at })
        }).collect();
        let selected = self.selected;
        self.rank();
        if self.mode == Mode::History { self.selected = selected; }
    }

    pub fn rank(&mut self) {
        let query = self.query.text.trim().to_lowercase();
        let mut ranked: Vec<_> = self.entries.iter().filter_map(|entry| {
            let score = if query.is_empty() { 1.0 } else {
                score(&query, &entry.title).max(score(&query, &entry.project_name))
            };
            (score > 0.0).then_some((entry, score))
        }).collect();
        ranked.sort_by(|(a, score_a), (b, score_b)| {
            score_b.total_cmp(score_a).then_with(|| b.updated_at.cmp(&a.updated_at))
                .then_with(|| a.project.cmp(&b.project)).then_with(|| a.session.cmp(&b.session))
        });
        self.total = ranked.len();
        self.hits = ranked.into_iter().take(100).map(|(entry, _)| Hit { project: entry.project, session: entry.session }).collect();
        self.selected = 0;
        self.space_prefix = None;
    }

    pub fn clear(&mut self) {
        self.query.clear();
        self.active = false;
        self.selected = 0;
        self.space_prefix=None;self.return_focus=None;
    }
}

// Same substring-first / ordered-subsequence policy as shared/search.ts.
fn score(query: &str, label: &str) -> f64 {
    if label.contains(query) { return 100.0 + query.chars().count() as f64 / label.chars().count().max(1) as f64; }
    let mut remaining = label.chars();
    let mut gaps = 0;
    for needle in query.chars() {
        let mut matched = false;
        for candidate in remaining.by_ref() {
            if candidate == needle { matched = true; break; }
            gaps += 1;
        }
        if !matched { return 0.0; }
    }
    10.0 / (1 + gaps) as f64
}

pub fn activate(s: &mut State, tx: &mut Tx) {
    s.project_browser.open = false;
    remember_focus(s,tx);
    s.finder.space_prefix=None;
    if !s.finder.active || s.finder.mode != Mode::Titles { crate::route_history::checkpoint(s); }
    if s.finder.mode != Mode::Titles { s.finder.query.clear(); }
    s.finder.mode = Mode::Titles;
    s.finder.active = true;
    s.finder.rank();
    tx.focus("thread-search", true);
    if !s.finder.hits.is_empty() { tx.scroll_into_view("finder-hit-0"); }
}

pub fn close(s: &mut State, tx: &mut Tx) {
    let restore=s.finder.return_focus.take();
    s.finder.clear();
    // The drawer and its opener can both disappear during search (e.g. Snap).
    match restore.as_deref() {
        Some("sidebar-toggle" | "workspace-menu") => tx.focus(crate::responsive::trigger(s),true),
        Some("sidebar-search") if crate::responsive::narrow(s) && !crate::responsive::is_open(s) => {
            tx.focus(crate::responsive::trigger(s),true);
        }
        Some(key) => tx.focus(key,true),
        None => focus_conversation(s,tx),
    }
}
pub fn remember_focus(s:&mut State,tx:&Tx){
    if !s.finder.active {
        s.finder.return_focus = if s.responsive.drawer {
            Some(crate::responsive::trigger(s).into())
        } else { tx.focused().map(str::to_owned) };
    }
    s.responsive.drawer=false;
    s.composer.editor_prefix=None;
}
pub fn focus_conversation(s: &State, tx: &mut Tx) {
    if s.conversation_visible()
        && let Some(key) = s.draft_key() { tx.focus(format!("composer-{key}"), true); }
    else if !s.detached && crate::responsive::is_open(s) { tx.focus("sidebar-search",true); }
    else if !s.detached && (crate::responsive::narrow(s) || s.preferences.sidebar_hidden) { tx.focus(crate::responsive::trigger(s),true); }
    else if !s.detached { tx.focus("sidebar-search", true); }
    else { tx.blur(); }
}

pub fn open(s: &mut State, index: usize, tx: &mut Tx) {
    if s.finder.mode == Mode::History { crate::history_search::open(s, index, tx); return; }
    let Some(hit) = s.finder.hits.get(index) else { return; };
    let project = hit.project;
    let Some(session) = s.projects.get(project).and_then(|p| p.sessions.get(hit.session)).cloned() else { return; };
    open_thread(s, session, tx);
    s.project = project;
    s.finder.clear();
    focus_conversation(s, tx);
}

pub fn input_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if s.shell.popup.is_some() { return false; }
    if shortcuts(s,event,tx){return true;}
    if !s.finder.active || s.finder.query.is_composing() { return false; }
    if event.mods.cmd && event.key == Key::Enter { return true; }
    let count = if s.finder.mode == Mode::Titles { s.finder.hits.len() } else { s.search.hits().len().min(100) };
    match event.key {
        Key::Down if count > 0 && !event.mods.cmd && !event.mods.alt && !event.mods.shift => {
            s.finder.selected = (s.finder.selected + 1).min(count - 1);
        }
        Key::Up if count > 0 && !event.mods.cmd && !event.mods.alt && !event.mods.shift => {
            s.finder.selected = s.finder.selected.saturating_sub(1);
        }
        Key::Enter if !event.mods.cmd && !event.mods.alt && !event.mods.shift => { open(s, s.finder.selected, tx); return true; }
        Key::Escape => { close(s, tx); return true; }
        _ => return false,
    }
    tx.scroll_into_view(format!("finder-hit-{}", s.finder.selected));
    true
}

// Rune reserves Enter and Escape during preedit, but modified shortcuts can
// still reach both the ancestor preview and the window's fallback handler.
pub fn composing(s: &State) -> bool {
    if s.finder.active { return s.finder.query.is_composing(); }
    s.draft_key().and_then(|key| s.composer.drafts.get(key))
        .is_some_and(|draft| draft.text.is_composing())
        || s.composer.vim_editor.as_ref().and_then(|(_, editor)| editor.command.as_ref())
            .is_some_and(|command| command.text.is_composing())
}

/// Preview-phase app shortcut routing: Ctrl+K works even inside native text/Vim fields.
pub fn shortcuts(s:&mut State,event:&KeyEvent,tx:&mut Tx)->bool{
    if s.retention.settings || s.retention.removal.is_some() || s.proposals.empty.details { s.finder.space_prefix=None; return false; }
    if s.startup.configured{let status=s.startup.status();if !status.ready||status.error.is_some(){s.finder.space_prefix=None;return false;}}
    if s.pins.limit_open||s.shell.popup.is_some()||s.preview.open||s.controls.stop_thread.is_some()||s.models.open||s.commands.open||s.project_browser.open||s.rename.open||s.choosing_project||s.schedules.editor.is_some()||s.schedules.confirmation.is_some()||crate::workspace_rail::modal_open(s){s.finder.space_prefix=None;return false;}
    let k=event.is_command('k')&&!event.mods.alt;
    let desktop=event.mods.cmd&&!event.mods.alt&&event.key==Key::Tab;
    if tx.key_repeat() || ((k || desktop) && composing(s)) {
        s.finder.space_prefix = None;
        return k || desktop;
    }
    if k||desktop{
        s.finder.space_prefix=None;
        if desktop&&s.finder.active{crate::search_workspace::cycle_scope(s,tx);}
        else if k&&(event.mods.shift||s.finder.active&&s.finder.mode==Mode::Titles){crate::history_search::activate(s,tx);}else{activate(s,tx);}
        return true;
    }
    let space=matches!(&event.key,Key::Text(value)if value==" ")&&!event.mods.cmd&&!event.mods.ctrl&&!event.mods.alt&&!event.mods.logo;
    // Native controls retain Space activation, and text fields retain literal
    // spaces. Only an unfocused app background owns the double-Space chord.
    if space&&!tx.text_focused()&&tx.focused().is_none()&&!s.finder.active{
        let now=std::time::Instant::now();
        if s.finder.space_prefix.take().is_some_and(|first|now.duration_since(first)<=std::time::Duration::from_millis(350)){activate(s,tx);}
        else{s.finder.space_prefix=Some(now);}return true;
    }
    s.finder.space_prefix=None;false
}
