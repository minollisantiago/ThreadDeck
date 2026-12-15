//! In-memory, bounded reading history. Store published data plus a measured row
//! anchor, never an estimated pixel scroll offset or a prompt draft.
use crate::{State, client::Message, rich_content::Node};
use rune::Tx;
use std::collections::{HashMap, HashSet, VecDeque};
struct Saved {
    messages: Vec<Message>, cursor: String, before: Option<String>, paged: bool,
    deleted: HashSet<String>, away: bool, anchor: Option<(String, f32)>, bytes: usize,
}
#[derive(Default)]
pub struct Reading { entries: HashMap<String, Saved>, order: VecDeque<String> }
fn node_bytes(node: &Node) -> usize {
    std::mem::size_of::<Node>() + match node {
        Node::Text(value) | Node::Heading(value) | Node::File(value) | Node::Unavailable(value) => value.len(),
        Node::Container(_, children) | Node::Group(children) => children.iter().map(node_bytes).sum(),
        Node::Embed { title, href, children } => title.len() + href.as_ref().map_or(0, String::len) + children.iter().map(node_bytes).sum::<usize>(),
        Node::Image { url, label, .. } => url.len() + label.len(), Node::Rule => 0,
    }
}
impl Reading {
    fn insert(&mut self, thread: String, saved: Saved) {
        self.entries.remove(&thread); self.order.retain(|id| id != &thread);
        if saved.bytes > 16 * 1024 * 1024 || saved.messages.len() > 5000 { return; }
        self.order.push_back(thread.clone()); self.entries.insert(thread, saved);
        while self.entries.len() > 8 || self.entries.values().map(|entry| entry.bytes).sum::<usize>() > 32 * 1024 * 1024 {
            if let Some(oldest) = self.order.pop_front() { self.entries.remove(&oldest); } else { break; }
        }
    }
}
pub fn leave(s: &mut State, tx: &mut Tx) {
    // Every section that takes the transcript out of the tree ends the scene.
    s.moonlight = None;
    if s.demo || s.replay_mode || s.cursor.is_empty() { return; }
    let Some(thread) = s.thread.clone() else { return; };
    let expanded = s.composer.expanded || s.catch_up.visible;
    let away = if s.catch_up.visible { s.catch_up.away } else if expanded { s.composer.editor_away } else { s.away };
    let bytes = s.messages.iter().map(|m| m.body.len() + m.rich.markdown.len() + m.rich.nodes.iter().map(node_bytes).sum::<usize>()
        + m.author.len() + m.attachments.iter().map(|file| file.filename.len() + file.url.as_ref().map_or(0, String::len)
            + file.proxy_url.as_ref().map_or(0, String::len) + 256).sum::<usize>() + 256).sum();
    let saved = Saved { messages: std::mem::take(&mut s.messages), cursor: s.cursor.clone(), before: s.before.clone(), paged: s.paged,
        deleted: s.deleted.clone(), away, anchor: if s.catch_up.visible { s.catch_up.anchor.clone() } else if expanded { s.composer.editor_anchor.clone() } else { None }, bytes };
    s.reading.insert(thread.clone(), saved);
    if away && !expanded { tx.read_anchor("message-rows", move |s: &mut State, anchor, _| {
        if let Some(saved) = s.reading.entries.get_mut(&thread) { saved.anchor = anchor; }
    }); }
}
pub fn restore(s: &mut State, tx: &mut Tx) {
    let Some(thread) = &s.thread else { return; };
    let Some(saved) = s.reading.entries.remove(thread) else { return; };
    s.reading.order.retain(|id| id != thread);
    s.messages = saved.messages; s.cursor = saved.cursor; s.before = saved.before; s.paged = saved.paged; s.deleted = saved.deleted;
    crate::unread::restored(s);
    s.away = saved.away;
    if saved.away && let Some((key, offset)) = saved.anchor.filter(|(key, _)| s.messages.iter().any(|message| &message.id == key)) { tx.scroll_key_to(key, offset); }
    else { tx.scroll_to_bottom(s.viewport_key()); }
    // Cached history is readable immediately, but send remains gated until a
    // fresh changes response confirms it. Never replay a cached backend error.
    s.transcript_stale = true;
}
pub fn keep_prepend(s: &State, tx: &mut Tx) {
    if s.navigation.active { return; }
    let generation = s.generation;
    tx.read_anchor("message-rows", move |s: &mut State, anchor, tx| {
        if generation == s.generation && !s.navigation.active && let Some((key, offset)) = anchor
            && s.messages.iter().any(|message| message.id == key) { tx.scroll_key_to(key, offset); }
    });
}
#[cfg(test)] mod tests {
    use super::*;
    fn saved(bytes: usize) -> Saved { Saved { messages: vec![], cursor: "cursor".into(), before: None, paged: false, deleted: HashSet::new(), away: true, anchor: Some(("row".into(), -13.0)), bytes } }
    #[test] fn reading_cache_evicts_oldest_and_rejects_oversized_threads() {
        let mut r = Reading::default(); for i in 0..10 { r.insert(i.to_string(), saved(100)); }
        assert_eq!(r.entries.len(), 8); assert!(!r.entries.contains_key("0"));
        r.insert("huge".into(), saved(17 * 1024 * 1024)); assert!(!r.entries.contains_key("huge"));
        for i in 0..4 { r.insert(format!("large-{i}"), saved(12 * 1024 * 1024)); }
        assert!(r.entries.values().map(|e| e.bytes).sum::<usize>() <= 32 * 1024 * 1024);
    }
}
