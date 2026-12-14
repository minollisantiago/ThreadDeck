//! Electron's pending-review semantics: seeing a summary is not a read receipt.
//! Previews only read published history; they never create prompts or agent work.
use crate::{State, client::{self, Message, Session}, shell, transcript};
use rune::{El, Latest, ScrollSpec, TextStyle, Tx, col, el, row, text};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, VecDeque}, fs, io::{Read, Write}, path::PathBuf, sync::LazyLock, time::Duration};
use regex::Regex;

#[derive(Clone)]
pub struct Entry { project: String, project_id: String, session: Session }
impl Entry {
    fn thread(&self) -> &str { self.session.thread_id.as_deref().unwrap_or("") }
    fn version(&self) -> u64 { self.session.response_at.unwrap_or(self.session.updated_at) }
    fn key(&self) -> String { format!("{}:{}", self.thread(), self.version()) }
}
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Marks { pub read: HashMap<String, u64>, pub reviewed: HashMap<String, u64> }
#[derive(Clone)]
pub struct Exchange { user: Option<String>, agent: Option<String>, stale: bool }
enum Preview { Loading, Ready(Exchange), Failed(String) }
pub struct CatchUp {
    pub visible: bool, pub tab_open: bool, pub anchor: Option<(String, f32)>, pub away: bool,
    pub initial_read: HashMap<String, u64>, entries: Vec<Entry>, reviewed: HashMap<String, u64>,
    cache: HashMap<String, Preview>, order: VecDeque<String>, queue: VecDeque<Entry>, busy: bool,
    pub worker: Latest<(String, Result<Exchange, String>)>, pub persist: Latest<Result<Marks, String>>,
    saved: Marks, writing: bool, retry: f64, path: PathBuf, error: Option<String>, disabled: bool,
}
fn path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or_else(|| std::env::var_os("XDG_STATE_HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")).join("ThreadDeckRunePrototype/review-seen.json")
}
fn load(path: &std::path::Path) -> Result<Marks, String> {
    let file = match fs::File::open(path) { Ok(f) => f, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Marks::default()), Err(e) => return Err(e.to_string()) };
    let mut data = Vec::new(); file.take(1024 * 1024).read_to_end(&mut data).map_err(|e| e.to_string())?;
    serde_json::from_slice(&data).map_err(|e| e.to_string())
}
fn merge(map: &mut HashMap<String, u64>, other: HashMap<String, u64>) { for (id, at) in other { map.entry(id).and_modify(|old| *old = (*old).max(at)).or_insert(at); } }
fn save(path: PathBuf, mut marks: Marks) -> Result<Marks, String> {
    let root = path.parent().ok_or("Review preferences directory unavailable")?; fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let mut options = fs::OpenOptions::new(); options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
    let lock = options.open(path.with_extension("lock")).map_err(|e| e.to_string())?; lock.lock().map_err(|e| e.to_string())?;
    let old = load(&path)?; merge(&mut marks.read, old.read); merge(&mut marks.reviewed, old.reviewed);
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let mut options = fs::OpenOptions::new(); options.write(true).create_new(true);
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
    let result = (|| { let mut f = options.open(&temporary)?; f.write_all(&serde_json::to_vec(&marks)?)?; f.sync_all()?; drop(f); fs::rename(&temporary, &path) })();
    if let Err(e) = result { let _ = fs::remove_file(temporary); return Err(e.to_string()); } drop(lock); Ok(marks)
}
impl CatchUp {
    pub fn new(disabled: bool) -> Self {
        let path = path(); let (marks, error) = if disabled { (Marks::default(), None) } else { match load(&path) { Ok(m) => (m, None), Err(e) => (Marks::default(), Some(e)) } };
        Self { visible: false, tab_open: false, anchor: None, away: false, initial_read: marks.read.clone(), entries: vec![], reviewed: marks.reviewed.clone(),
            cache: HashMap::new(), order: VecDeque::new(), queue: VecDeque::new(), busy: false, worker: Latest::default(), persist: Latest::default(), saved: marks,
            writing: false, retry: 0.0, path, error, disabled }
    }
}
pub fn unread(s: &State, session: &Session) -> bool { session.thread_id.as_ref().is_some_and(|id| crate::read_actions::contains(s, id) || (session.agent_count == 0 && session.response_at.is_some_and(|at| at > s.seen.get(id).copied().unwrap_or(0)))) }
fn pending(s: &State) -> Vec<Entry> {
    s.projects.iter().flat_map(|p| p.sessions.iter().filter(|session| unread(s, session)).map(|session| Entry { project: p.name.clone(), project_id: if p.id.is_empty() { p.name.clone() } else { p.id.clone() }, session: session.clone() })).collect()
}
pub fn unseen(s: &State) -> usize { pending(s).iter().filter(|entry| entry.version() > s.catch_up.reviewed.get(entry.thread()).copied().unwrap_or(0)).count() }
pub fn sync(s: &mut State) { if !s.catch_up.disabled { if let Ok(marks) = load(&s.catch_up.path) { merge(&mut s.seen, marks.read); merge(&mut s.catch_up.reviewed, marks.reviewed); } } }
pub fn flush(s: &mut State) {
    if s.catch_up.disabled { return; }
    let desired = Marks { read: s.seen.clone(), reviewed: s.catch_up.reviewed.clone() };
    if desired != s.catch_up.saved { if let Ok(marks) = save(s.catch_up.path.clone(), desired) { s.catch_up.saved = marks; } }
}
pub fn flush_checked(s: &mut State) -> Result<(), String> {
    if s.catch_up.disabled { return Ok(()); }
    let marks = save(s.catch_up.path.clone(), Marks { read: s.seen.clone(), reviewed: s.catch_up.reviewed.clone() })?;
    merge(&mut s.seen, marks.read.clone()); s.catch_up.saved = marks; Ok(())
}
fn update_batch(s: &mut State) {
    let pending = pending(s);
    for entry in pending {
        s.catch_up.reviewed.entry(entry.thread().into()).and_modify(|at| *at = (*at).max(entry.version())).or_insert(entry.version());
        if let Some(old) = s.catch_up.entries.iter_mut().find(|old| old.thread() == entry.thread()) { *old = entry; } else { s.catch_up.entries.push(entry); }
    }
    for entry in &mut s.catch_up.entries {
        if let Some(session) = s.projects.iter().flat_map(|p| &p.sessions).find(|session| session.thread_id.as_deref() == Some(entry.thread())) { entry.session = session.clone(); }
    }
    let mut groups = HashMap::new(); for entry in &s.catch_up.entries { let next = groups.len(); groups.entry(entry.project_id.clone()).or_insert(next); }
    s.catch_up.entries.sort_by(|a, b| groups[&a.project_id].cmp(&groups[&b.project_id]).then_with(|| attention(&b.session.status).cmp(&attention(&a.session.status))).then_with(|| b.session.updated_at.cmp(&a.session.updated_at)));
}
pub fn open(s: &mut State, tx: &mut Tx) {
    s.finder.clear();
    s.schedules.visible = false;
    s.proposals.visible = false;
    s.plugins.visible = false;
    if !s.catch_up.visible {
        s.catch_up.away = if s.composer.expanded { s.composer.editor_away } else { s.away };
        if s.composer.expanded { s.catch_up.anchor = s.composer.editor_anchor.clone(); }
        else { let generation = s.generation; tx.read_anchor("message-rows", move |s: &mut State, anchor, _| { if generation == s.generation && s.catch_up.visible { s.catch_up.anchor = anchor; } }); }
    }
    if !s.catch_up.tab_open { s.catch_up.entries.clear(); }
    s.catch_up.tab_open = true; s.catch_up.visible = true; update_batch(s);
}
pub fn leave(s: &mut State, tx: &mut Tx) {
    if !s.catch_up.visible { return; } s.catch_up.visible = false; s.away = s.catch_up.away;
    if let Some((key, offset)) = s.catch_up.anchor.take().filter(|(key, _)| s.messages.iter().any(|m| &m.id == key)) { tx.scroll_key_to(key, offset); }
    else { tx.scroll_to_bottom(s.viewport_key()); }
}
fn excerpt(value: &str) -> Option<String> {
    static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)```.*?```").unwrap());
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]+)\]\([^)]*\)").unwrap());
    static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://\S+").unwrap());
    static META: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^-# .*$").unwrap());
    let value = META.replace_all(value, ""); let value = CODE.replace_all(&value, " [code] "); let value = LINK.replace_all(&value, "$1"); let value = URL.replace_all(&value, "[link]");
    let plain: String = value.chars().filter(|c| !"#*_`~".contains(*c)).collect(); let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.is_empty() { None } else if plain.chars().count() > 440 { Some(format!("{}…", plain.chars().take(439).collect::<String>())) } else { Some(plain) }
}
fn exchange(messages: &[Message], stale: bool) -> Exchange {
    let mut user = None; let mut agent = None; let mut i = 0;
    while i < messages.len() {
        let end = transcript::group_end(messages, i); let source = messages[i..=end].iter().map(transcript::body).collect::<Vec<_>>().join("\n\n");
        if let Some(value) = excerpt(&source) { if transcript::role(&messages[i]) == transcript::Role::Assistant { agent = Some(value); } else { user = Some(value); } }
        i = end + 1;
    } Exchange { user, agent, stale }
}
fn request(s: &mut State, entry: Entry, retry: bool) {
    let key = entry.key(); if retry { s.catch_up.cache.remove(&key); }
    if !s.catch_up.cache.contains_key(&key) {
        while s.catch_up.order.len() >= 128 { if let Some(old) = s.catch_up.order.pop_front() { s.catch_up.cache.remove(&old); } }
        s.catch_up.order.push_back(key.clone()); s.catch_up.cache.insert(key, Preview::Loading); s.catch_up.queue.push_back(entry);
    }
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if s.catch_up.disabled { return false; } let mut changed = false;
    if s.window_focused && !s.finder.active && s.controls.supports("history") && s.chat_header.connected() && !s.plugins.visible && !s.proposals.visible && !s.schedules.visible && !s.catch_up.visible && !s.composer.expanded && !s.preview.open && !s.project_browser.open && !s.rename.open && !s.models.open && !s.commands.open && s.controls.stop_thread.is_none() && s.shell.popup.is_none() && !s.away && !s.transcript_stale && !s.cursor.is_empty()
        && s.messages.iter().any(|m| transcript::role(m) == transcript::Role::Assistant) {
        if let Some(session) = s.projects.iter().flat_map(|p| &p.sessions).find(|session| session.thread_id == s.thread) {
            if let Some(thread) = &s.thread {
                if !crate::read_actions::contains(s, thread) || s.manual_read_allowed {
                    let session = session.clone(); let at = session.response_at.unwrap_or(0);
                    let seen = s.seen.entry(thread.clone()).or_default(); if at > *seen { *seen = at; changed = true; }
                    if crate::read_actions::contains(s, thread) { crate::read_actions::mark(s, &session, false); changed = true; }
                }
            }
        }
    }
    if s.catch_up.visible { let before: Vec<_> = s.catch_up.entries.iter().map(Entry::key).collect(); update_batch(s); changed |= before != s.catch_up.entries.iter().map(Entry::key).collect::<Vec<_>>(); }
    if let Some((key, result)) = s.catch_up.worker.take() {
        s.catch_up.busy = false; changed = true;
        if s.catch_up.cache.contains_key(&key) { s.catch_up.cache.insert(key, match result { Ok(preview) => Preview::Ready(preview), Err(e) => Preview::Failed(e) }); }
    }
    if s.catch_up.visible && !s.catch_up.busy && let Some(entry) = s.catch_up.queue.pop_front() {
        s.catch_up.busy = true; let key = entry.key(); let thread = entry.thread().to_owned();
        s.catch_up.worker.request((s.port, key, thread), |(port, key, thread)| {
            let result = client::fetch_update(port, &thread, "").map(|update| {
                let messages = update.changes.into_iter().filter_map(|change| if let client::Change::Upsert(m) = change { Some(m) } else { None }).collect::<Vec<_>>(); exchange(&messages, update.stale)
            }); (key, result)
        });
    }
    if let Some(result) = s.catch_up.persist.take() { s.catch_up.writing = false; changed = true; match result {
        Ok(marks) => { merge(&mut s.seen, marks.read.clone()); merge(&mut s.catch_up.reviewed, marks.reviewed.clone()); s.catch_up.saved = marks; },
        Err(error) => { s.catch_up.error = Some(format!("Review preferences could not be saved: {error}")); s.catch_up.retry = now + 10.0; }
    } }
    let desired = Marks { read: s.seen.clone(), reviewed: s.catch_up.reviewed.clone() };
    if !s.catch_up.writing && desired != s.catch_up.saved && now >= s.catch_up.retry { s.catch_up.writing = true; s.catch_up.persist.request((s.catch_up.path.clone(), desired), |(path, marks)| save(path, marks)); }
    if !s.catch_up.writing && now < s.catch_up.retry { tx.wake_after(Duration::from_secs_f64(s.catch_up.retry - now)); }
    changed
}
fn attention(status: &str) -> bool { ["input", "permission", "error"].contains(&status) }
fn action(s: &State, key: String, label: &str, callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme(); el().key(key).role("button").label(label).help(label).focusable(true).min_h(30.0).radius(5.0).focus_ring(2.0, 3.0, t.ink).hover_fill(t.row)
        .child(text(label).font(TextStyle::new(11.0, 400.0).lh(19.8)).color(t.ink)).on_press(callback)
}
pub fn trigger(s: &State) -> El {
    let t = s.preferences.theme(); let count = unseen(s);
    let label = if count == 0 { "Review summary".into() } else { format!("Review summary ({count} unseen {})", if count == 1 {"thread"} else {"threads"}) };
    let motion=rune::Curve::tween(0.15,rune::Easing::cubic(0.4,0.0,0.2,1.0));
    let mut button = el().key("catch-up-trigger").role("button").label(&label).help(label).help_side(rune::Side::Right).help_delay(0.35).focusable(true).size(36.0, 36.0).min_h(36.0).center().radius(8.0).hover_fill(t.row).focus_fill(t.row).hover_group().hover_motion(motion,motion).focus_ring(2.0, 2.0, t.accent)
        .fill(if s.catch_up.visible { crate::appearance::mix(t.accent, t.surface, 0.12) } else { t.surface }).child(crate::workspace_rail::symbol("Newspaper", if s.catch_up.visible { t.ink } else { t.muted },true).group_color(t.text));
    if count > 0 { button = button.child(el().absolute(-7.0, -7.0).min_w(17.0).h(17.0).px(4.0).radius(9.0).fill(t.accent).outline(2.0,0.0,t.surface).center().child(text(if count>99 {"99+".into()} else {count.to_string()}).font(TextStyle::new(9.0, 700.0)).color(t.ground)).a11y_hidden()); }
    button.on_press(open)
}
pub fn tabs(s: &State) -> El {
    let t = s.preferences.theme(); let mut tabs = row().key("catch-up-tabs").role("navigation").label("Workspace tabs").w_full().min_h(42.0).px(14.0).gap(6.0).border_sides([0.0, 0.0, 1.0, 0.0], t.rule)
        .child(action(s, "review-tab".into(), "Review summary", open).border_sides([0.0, 0.0, if s.catch_up.visible { 2.0 } else { 0.0 }, 0.0], t.accent))
        .child(el().key("review-close").role("button").label("Close review summary tab").help("Close review summary tab").focusable(true).size(26.0, 30.0).center().radius(5.0).hover_fill(t.row).focus_ring(2.0, 3.0, t.ink).child(shell::icon(s, "X", 12.0, t.muted))
            .on_press(|s: &mut State, tx: &mut Tx| { leave(s, tx); s.catch_up.tab_open = false; s.catch_up.entries.clear(); }));
    if s.thread.is_some() { tabs = tabs.child(action(s, "review-session-tab".into(), &s.title, leave).max_w(450.0)); } tabs
}
fn review_row(s: &State, i: usize) -> El {
    let t = s.preferences.theme(); let entry = &s.catch_up.entries[i]; let mut out = col().w_full();
    if i == 0 || s.catch_up.entries[i - 1].project_id != entry.project_id {
        let count = s.catch_up.entries.iter().filter(|e| e.project_id == entry.project_id).count();
        out = out.child(row().w_full().gap(10.0).center_y().pt(if i == 0 { 0.0 } else { 28.0 }).pb(14.0)
            .child(text("#").font(TextStyle::new(15.0, 500.0).lh(23.25)).color(t.subtle))
            .child(text(entry.project.clone()).font(TextStyle::new(15.0, 500.0).lh(23.25)).color(t.text).min_w(0.0).truncate())
            .child(text(format!("{count} {}", if count == 1 { "thread" } else { "threads" })).font(TextStyle::new(10.0, 400.0)).color(t.muted).pl(4.0)));
    }
    let label = if entry.session.status == "working" || entry.session.agent_count > 0 { "Still working" } else { match entry.session.status.as_str() { "input" => "Needs your input", "permission" => "Permission needed", "error" => "Needs attention", _ => "New response" } };
    let mut card = col().w_full().pt(19.0).pb(22.0).border_sides([1.0, 0.0, 0.0, 0.0], t.rule)
        .child(row().w_full().gap(16.0)
            .child(text(entry.session.title.clone()).font(TextStyle::new(13.0, 500.0).lh(20.15)).color(t.text).grow(1.0).min_w(0.0).wrap())
            .child(text(label).font(TextStyle::new(9.0, 400.0).lh(13.95)).color(if attention(&entry.session.status) { t.ink } else { t.muted }).px(7.0).py(3.0).radius(4.0)
                .fill(if attention(&entry.session.status) { crate::appearance::mix(t.accent, t.surface, 0.1) } else { t.row })));
    card = match s.catch_up.cache.get(&entry.key()) {
        None | Some(Preview::Loading) => card.child(text("Loading the latest exchange…").role("status").font(TextStyle::new(11.0, 400.0).lh(19.8)).color(t.muted).py(12.0)),
        Some(Preview::Failed(error)) => { let entry = entry.clone(); card.child(text(format!("The latest exchange could not be loaded. {error}")).font(TextStyle::new(11.0, 400.0)).color(t.muted).w_full().wrap().py(12.0))
            .child(action(s, format!("review-retry-{}", entry.thread()), "Retry", move |s, tx| { request(s, entry.clone(), true); tx.request_poll(); })) },
        Some(Preview::Ready(exchange)) => {
            for (author, value) in [("You", &exchange.user), ("Agent", &exchange.agent)] { if let Some(value) = value { card = card.child(row().w_full().gap(0.0).py(8.0)
                .child(text(author).font(TextStyle::new(10.0, 400.0).lh(22.2)).color(t.text).w(52.0))
                .child(text(value.clone()).selectable(true).font(TextStyle::new(12.0, 400.0).lh(22.2)).color(t.muted).grow(1.0).min_w(0.0).wrap())); } }
            if exchange.user.is_none() && exchange.agent.is_none() { card = card.child(text("No text preview available. Open the thread to view its activity.").font(TextStyle::new(11.0, 400.0)).color(t.muted).w_full().wrap()); }
            if exchange.stale { card = card.child(text("Cached exchange · latest activity may be unavailable.").font(TextStyle::new(11.0, 400.0)).color(t.muted).w_full().wrap()); } card
        }
    };
    let session = entry.session.clone(); let thread = entry.thread().to_owned();
    card = card.child(action(s, format!("review-open-{thread}"), "Open thread →", move |s, tx| { crate::open_thread(s, session.clone(), tx); }).pt(10.0));
    let entry = entry.clone(); out.child(card.on_visible(move |s: &mut State, visible, tx| { if visible && s.catch_up.visible { request(s, entry.clone(), false); tx.request_poll(); } }))
}
pub fn view(s: &State) -> El {
    let t = s.preferences.theme(); let mut content = col().key("review-summary-content").w_full().max_w(960.0).gap(0.0)
        .child(text("Pending review").font(TextStyle::new(16.0, 500.0).lh(24.0)).color(t.text).pb(24.0));
    if !s.chat_header.connected() { content = content.child(text("Connection unavailable or stale. This overview may not include the latest activity.").role("status").font(TextStyle::new(11.0, 400.0)).color(t.muted).w_full().wrap().pb(16.0)); }
    if let Some(error) = &s.catch_up.error { content = content.child(text(error.clone()).role("status").font(TextStyle::new(11.0, 400.0)).color(t.muted).w_full().wrap()); }
    content = if s.catch_up.entries.is_empty() { content.child(text("No unread threads to review.").font(TextStyle::new(11.0, 400.0).lh(19.8)).color(t.muted)) }
        else { content.child(col().key("review-summary-rows").w_full().growth(rune::GrowthSpec::default()).virtual_rows(s.catch_up.entries.len(), 270.0, |s: &State, i| s.catch_up.entries[i].thread().into(), review_row)) };
    col().key("review-summary").role("region").label("Review summary").w_full().grow(1.0).min_h(0.0).items_center().px(46.0).pt(28.0).pb(40.0).scroll(ScrollSpec::default()).child(content)
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn preview_normalizes_published_markdown_without_generating_a_summary() {
        assert_eq!(excerpt("## Done\n\nSee [details](https://example.com).\n```rust\nfn main() {}\n```\n-# hidden metadata").as_deref(), Some("Done See details. [code]"));
        assert_eq!(excerpt(&"é".repeat(500)).unwrap().chars().count(), 440);
    }
    #[test] fn reviewed_versions_are_monotonic_and_distinct_from_read_receipts() {
        let mut marks = Marks::default(); marks.reviewed.insert("thread".into(), 10); assert!(marks.read.is_empty());
        merge(&mut marks.reviewed, HashMap::from([("thread".into(), 5)])); assert_eq!(marks.reviewed["thread"], 10);
    }
}
