//! Resume at a whole published response, including edits to an existing chunk.
use crate::{State, client::Message, transcript::{self, Role}};
use rune::Tx;
use std::{collections::HashMap, hash::{Hash, Hasher}};

pub struct Checkpoint { last: Option<u64>, replies: HashMap<String, u64> }
#[derive(Default)]
pub struct Unread { baseline: Option<Checkpoint>, read_at: Option<u64>, pub target: Option<String>, resume: bool }
fn fingerprint(message: &Message) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    transcript::body(message).hash(&mut hash); message.edited_at.hash(&mut hash);
    for file in &message.attachments { file.id.hash(&mut hash); file.filename.hash(&mut hash); file.size.hash(&mut hash); }
    hash.finish()
}
impl Checkpoint {
    pub fn new(messages: &[Message]) -> Self {
        Self { last: messages.iter().filter_map(|m| m.id.parse::<u64>().ok()).max(), replies: messages.iter()
            .filter(|m| transcript::role(m) == Role::Assistant).map(|m| (m.id.clone(), fingerprint(m))).collect() }
    }
    fn changed(&self, message: &Message) -> bool {
        self.last.is_some_and(|last| message.id.parse::<u64>().is_ok_and(|id| id > last))
            || self.replies.get(&message.id).is_some_and(|old| *old != fingerprint(message))
    }
}
pub fn enter(s: &mut State) {
    s.unread = Unread::default();
    s.unread.read_at = s.thread.as_ref().and_then(|id| s.seen.get(id)).copied().filter(|at| *at > 0);
    s.unread.resume = true;
}
pub fn restored(s: &mut State) { s.unread.baseline = Some(Checkpoint::new(&s.messages)); }
pub fn leaving_tail(s: &mut State) {
    if s.unread.target.is_none() { s.unread.baseline = Some(Checkpoint::new(&s.messages)); s.unread.read_at = None; s.unread.resume = false; }
}
fn after(message: &Message, at: u64) -> bool {
    [&message.timestamp, message.edited_at.as_ref().unwrap_or(&message.timestamp)].iter().any(|value|
        chrono::DateTime::parse_from_rfc3339(value).is_ok_and(|date| date.timestamp_millis() > 0 && date.timestamp_millis() as u64 > at))
}
pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    if s.replay_mode || s.busy || s.transcript_stale || s.cursor.is_empty() || s.unread.target.is_some() { return false; }
    let index = s.messages.iter().position(|m| transcript::role(m) == Role::Assistant &&
        if let Some(baseline) = &s.unread.baseline { baseline.changed(m) } else { s.unread.read_at.is_some_and(|at| after(m, at)) });
    if let Some(index) = index {
        let id = s.messages[transcript::group_start(&s.messages, index)].id.clone();
        s.unread.target = Some(id.clone());
        if s.unread.resume && !s.finder.active && !s.navigation.active && s.navigation.target.is_none() && s.conversation_visible() && !s.composer.expanded {
            s.away = true; tx.scroll_into_view(id);
        }
        s.unread.baseline = None; s.unread.read_at = None; s.unread.resume = false;
        return true;
    }
    if s.unread.resume { s.unread.baseline = None; s.unread.read_at = None; s.unread.resume = false; }
    false
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn unread_boundary_keeps_the_divider_without_a_resume_button() {
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;s.thread=Some("100000000000000001".into());
        let mut message=crate::replay::stress_messages().into_iter().find(|m|transcript::role(m)==Role::Assistant).unwrap();
        message.body="Unread published response".into();s.messages=vec![message];
        let index=s.messages.iter().position(|m|transcript::role(m)==Role::Assistant).unwrap();
        let target=s.messages[transcript::group_start(&s.messages,index)].id.clone();s.unread.target=Some(target.clone());
        let mut rt=rune::Runtime::new(s,crate::ui::view,(1440.0,940.0),rune::Env::new(true,1.0));rt.frame(0.0);
        assert!(rt.find("resume-reading").is_none());assert!(rt.find("unread-divider").is_some());
        assert_eq!(rt.state.unread.target.as_deref(),Some(target.as_str()));assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn detects_appended_responses_and_edits_but_not_old_prepended_history() {
        let mut messages = crate::replay::stress_messages();
        for (i, message) in messages.iter_mut().enumerate() { message.id = (100 + i).to_string(); }
        let baseline = Checkpoint::new(&messages);
        let message = messages.iter_mut().find(|m| transcript::role(m) == Role::Assistant).unwrap();
        assert!(!baseline.changed(message)); message.body.push_str(" continued"); assert!(baseline.changed(message));
        let mut older = message.clone(); older.id = "1".into(); assert!(!baseline.changed(&older));
        let mut newer = message.clone(); newer.id = u64::MAX.to_string(); assert!(baseline.changed(&newer));
    }
    #[test] fn read_timestamp_handles_edited_messages_and_rejects_invalid_dates() {
        let mut message = crate::replay::stress_messages().remove(0);
        message.timestamp = "2026-12-10T00:00:00Z".into(); message.edited_at = Some("2026-12-10T00:01:00Z".into());
        let at = chrono::DateTime::parse_from_rfc3339(&message.timestamp).unwrap().timestamp_millis() as u64;
        assert!(after(&message, at)); message.edited_at = None; assert!(!after(&message, at));
        message.timestamp = "unknown".into(); assert!(!after(&message, at));
    }
}
