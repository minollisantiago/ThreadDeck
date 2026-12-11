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
}

impl Finder {
    pub fn new() -> Self {
        Self { query: TextEdit::new(""), active: false, hits: vec![], selected: 0,
            total: 0, mode: Mode::Titles, entries: vec![] }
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
    }

    pub fn clear(&mut self) {
        self.query.clear();
        self.active = false;
        self.selected = 0;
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
    if !s.finder.active || s.finder.mode != Mode::Titles { crate::route_history::checkpoint(s); }
    if s.preferences.sidebar_hidden { tx.instant(); }
    s.preferences.sidebar_hidden = false;
    if s.finder.mode != Mode::Titles { s.finder.query.clear(); }
    s.finder.mode = Mode::Titles;
    s.finder.active = true;
    s.finder.rank();
    tx.focus("thread-search", true);
    if !s.finder.hits.is_empty() { tx.scroll_into_view("finder-hit-0"); }
}

pub fn open(s: &mut State, index: usize, tx: &mut Tx) {
    if s.finder.mode == Mode::History { crate::history_search::open(s, index, tx); return; }
    let Some(hit) = s.finder.hits.get(index) else { return; };
    let project = hit.project;
    let Some(session) = s.projects.get(project).and_then(|p| p.sessions.get(hit.session)).cloned() else { return; };
    open_thread(s, session, tx);
    s.project = project;
    s.finder.clear();
    tx.focus("thread-search", true);
}

pub fn input_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if s.shell.popup.is_some() { return false; }
    if matches!(event.key, Key::Command('k')) && event.mods.cmd && !event.mods.alt {
        if event.mods.shift { crate::history_search::activate(s, tx); } else { activate(s, tx); }
        return true;
    }
    if !s.finder.active { return false; }
    let count = if s.finder.mode == Mode::Titles { s.finder.hits.len() } else { s.search.hits().len() };
    match event.key {
        Key::Down if count > 0 => {
            s.finder.selected = (s.finder.selected + 1).min(count - 1);
        }
        Key::Up if count > 0 => {
            s.finder.selected = s.finder.selected.saturating_sub(1);
        }
        Key::Escape => { s.finder.clear(); tx.blur(); return true; }
        _ => return false,
    }
    tx.scroll_into_view(format!("finder-hit-{}", s.finder.selected));
    true
}
