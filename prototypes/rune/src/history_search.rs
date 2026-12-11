use crate::{State, client::{self, Session}, finder::Mode, open_thread};
use percent_encoding::{NON_ALPHANUMERIC, percent_encode};
use rune::{Latest, Tx};
use serde::Deserialize;
use std::time::Duration;

#[derive(Clone, Deserialize)]
pub struct Hit {
    pub title: String,
    pub project: String,
    #[serde(rename = "threadId")]
    pub thread_id: String,
    pub excerpt: String,
}

#[derive(Deserialize)]
pub struct Response {
    pub hits: Vec<Hit>,
    pub indexing: bool,
    pub indexed: usize,
    pub error: Option<String>,
}

pub struct Search {
    pub worker: Latest<(u64, Result<Response, String>)>,
    pub data: Option<Response>,
    pub error: Option<String>,
    pub loading: bool,
    revision: u64,
    dirty: bool,
    visible: bool,
    due: Option<f64>,
}

impl Search {
    pub fn new() -> Self {
        Self { worker: Latest::default(), data: None, error: None, loading: false,
            revision: 0, dirty: false, visible: false, due: None }
    }

    pub fn invalidate(&mut self) {
        self.revision += 1;
        self.dirty = true;
        self.loading = true;
        self.data = None;
        self.error = None;
    }

    pub fn hits(&self) -> &[Hit] { self.data.as_ref().map_or(&[], |data| data.hits.as_slice()) }

    pub fn poll(&mut self, enabled: bool, demo: bool, port: u16, query: &str, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if enabled != self.visible {
            self.visible = enabled;
            if enabled { self.invalidate(); }
            else { self.revision += 1; self.due = None; self.dirty = false; self.loading = false; }
            changed = true;
        }
        if let Some((revision, result)) = self.worker.take() {
            if enabled && revision == self.revision {
                self.loading = false;
                match result {
                    Ok(data) => {
                        self.due = (data.indexing || data.error.is_some()).then_some(now + 3.0);
                        self.error = data.error.clone();
                        self.data = Some(data);
                    }
                    Err(error) => { self.error = Some(error); self.data = None; self.due = Some(now + 3.0); }
                }
                changed = true;
            }
        }
        if !enabled { return changed; }
        if self.dirty { self.dirty = false; self.due = Some(now + 0.12); }
        if self.due.is_some_and(|due| now >= due) {
            self.due = None;
            self.loading = true;
            let revision = self.revision;
            let query = query.trim().to_owned();
            if demo {
                self.data = Some(demo_response(&query)); self.loading = false; self.error = None;
            } else {
                self.worker.request((port, query, revision), |(port, query, revision)| {
                    let query = percent_encode(query.as_bytes(), NON_ALPHANUMERIC);
                    let result = client::get(port, &format!("/api/search?q={query}"))
                        .and_then(|value| serde_json::from_value(value).map_err(|e| e.to_string()));
                    (revision, result)
                });
            }
            changed = true;
        }
        if let Some(due) = self.due { tx.wake_after(Duration::from_secs_f64((due - now).max(0.01))); }
        changed
    }
}

fn demo_response(query: &str) -> Response {
    let hits = vec![
        Hit { title: "Search worker performance".into(), project: "ThreadDeck".into(), thread_id: "1580548865910898689".into(),
            excerpt: "We found the quiet lagoon inside a published message, not in the thread title.".into() },
        Hit { title: "Café Unicode navigation".into(), project: "Sandbox".into(), thread_id: "1580548865910898691".into(),
            excerpt: "Notes from the quiet lagoon: café, Unicode, and historical message search.".into() },
    ].into_iter().filter(|hit| query.is_empty() || format!("{} {} {}", hit.title, hit.project, hit.excerpt).to_lowercase().contains(&query.to_lowercase())).collect();
    Response { hits, indexing: false, indexed: 6, error: None }
}

pub fn activate(s: &mut State, tx: &mut Tx) {
    if !s.finder.active || s.finder.mode != Mode::History { crate::route_history::checkpoint(s); }
    if s.preferences.sidebar_hidden { tx.instant(); }
    s.preferences.sidebar_hidden = false;
    s.finder.mode = Mode::History;
    s.finder.query.clear();
    s.finder.selected = 0;
    s.finder.active = true;
    s.search.invalidate();
    tx.focus("thread-search", true);
}

pub fn open(s: &mut State, index: usize, tx: &mut Tx) {
    if s.search.loading { return; }
    let Some(hit) = s.search.hits().get(index).cloned() else { return; };
    if !(17..=20).contains(&hit.thread_id.len()) || !hit.thread_id.bytes().all(|b| b.is_ascii_digit()) {
        s.search.error = Some("This result has no available Discord thread.".into());
        return;
    }
    let exact = s.projects.iter().position(|p| p.sessions.iter().any(|session| session.thread_id.as_deref() == Some(&hit.thread_id)));
    let named: Vec<_> = s.projects.iter().enumerate().filter(|(_, p)| p.name == hit.project).map(|(i, _)| i).collect();
    let Some(project) = exact.or_else(|| (named.len() == 1).then(|| named[0])) else {
        s.search.error = Some("Project unavailable or ambiguous. Refresh projects and try again.".into());
        return;
    };
    let query = s.finder.query.text.clone();
    open_thread(s, Session { id: String::new(), title: hit.title, thread_id: Some(hit.thread_id), guild_id: None, status: "idle".into(), updated_at: 0, response_at: None, agent_count: 0 }, tx);
    s.project = project;
    s.finder.clear();
    s.navigation.start(&query);
    tx.focus("thread-search", true);
}
