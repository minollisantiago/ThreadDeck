use crate::{State, load_older};
use rune::{TextEdit, Tx};

#[derive(Default)]
pub struct Navigation {
    pub open: bool,
    pub query: TextEdit, pub target: Option<String>, pub status: String,
    pub active: bool, remaining: usize, previous_len: usize, previous_before: Option<String>,
    before_target: Option<String>, searched_query: String,
}

impl Navigation {
    pub fn start(&mut self, query: &str) {
        self.open = true;
        self.query = TextEdit::new(query.to_owned());
        self.target = None; self.remaining = 20; self.previous_len = usize::MAX; self.previous_before = None;
        self.before_target = None; self.searched_query = query.to_owned();
        self.active = !query.trim().is_empty();
        self.status = if self.active { "Finding a published message matching these words…" } else { "" }.into();
    }
}

fn matching_ids(s: &State) -> Vec<String> {
    s.messages.iter().filter(|m| matches(&crate::transcript::body(m), &s.navigation.query.text)).map(|m| m.id.clone()).collect()
}
fn reveal(s: &mut State, id: String, tx: &mut Tx) {
    let ids = matching_ids(s); let index = ids.iter().position(|value| value == &id).unwrap_or(0);
    s.navigation.status = format!("Match {} of {} loaded{}", index + 1, ids.len(), if s.before.is_some() { " · Previous can search older history" } else { "" });
    s.navigation.target = Some(id.clone()); s.navigation.active = false; s.navigation.before_target = None;
    s.away = true; tx.scroll_into_view(id);
}
pub fn step(s: &mut State, previous: bool, tx: &mut Tx) {
    if s.navigation.active { return; }
    if s.navigation.searched_query != s.navigation.query.text || s.navigation.target.is_none() {
        let query = s.navigation.query.text.clone(); s.navigation.start(&query); return;
    }
    let ids = matching_ids(s); if ids.is_empty() { let query = s.navigation.query.text.clone(); s.navigation.start(&query); return; }
    let index = ids.iter().position(|id| Some(id) == s.navigation.target.as_ref()).unwrap_or(ids.len() - 1);
    if previous && index == 0 && s.before.is_some() {
        s.navigation.before_target = s.navigation.target.clone(); s.navigation.active = true; s.navigation.remaining = 20;
        s.navigation.previous_len = usize::MAX; s.navigation.previous_before = None; s.navigation.status = "Finding an older matching published message…".into();
    } else { reveal(s, ids[if previous { (index + ids.len() - 1) % ids.len() } else { (index + 1) % ids.len() }].clone(), tx); }
}

pub fn matches(body: &str, query: &str) -> bool {
    let tokens: Vec<_> = query.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty()).map(str::to_lowercase).collect();
    let body = body.to_lowercase();
    !tokens.is_empty() && tokens.iter().all(|token| body.contains(token))
}

pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    if !s.navigation.active || s.busy || s.loading_older || s.replay_mode { return false; }
    if s.navigation.previous_len != s.messages.len() || s.navigation.previous_before != s.before {
        s.navigation.previous_len = s.messages.len();
        s.navigation.previous_before = s.before.clone();
        let end = s.navigation.before_target.as_ref().and_then(|id| s.messages.iter().position(|m| &m.id == id)).unwrap_or(s.messages.len());
        if let Some(id) = s.messages[..end].iter().rev().find(|m| matches(&crate::transcript::body(m), &s.navigation.query.text)).map(|m| m.id.clone()) {
            reveal(s, id, tx);
            return true;
        }
        if s.before.is_none() {
            if s.navigation.before_target.is_some() && let Some(id) = matching_ids(s).last() { reveal(s, id.clone(), tx); return true; }
            s.navigation.active = false;
            s.navigation.status = "No published message matches all query words. The index may match metadata or unpublished agent text.".into();
            return true;
        }
        if s.navigation.remaining == 0 {
            s.navigation.active = false;
            s.navigation.status = "Searched 20 pages. Find again to continue through older history.".into();
            return true;
        }
        s.navigation.remaining -= 1;
        s.away = true;
        load_older(s);
        return true;
    }
    if s.older_error.is_some() {
        s.navigation.active = false;
        s.navigation.status = "History loading stopped. Find again to retry.".into();
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn published_text_matching() {
        assert!(super::matches("Café has a quiet lagoon", "lagoon café"));
        assert!(!super::matches("lagoon", "lagoon café"));
        assert!(!super::matches("anything", "!!!"));
    }
}
