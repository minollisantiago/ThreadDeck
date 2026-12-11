use crate::{State, load_older};
use rune::{TextEdit, Tx};

#[derive(Default)]
pub struct Navigation {
    pub open: bool,
    pub query: TextEdit, pub target: Option<String>, pub status: String,
    pub active: bool, remaining: usize, previous_len: usize, previous_before: Option<String>,
}

impl Navigation {
    pub fn start(&mut self, query: &str) {
        self.open = true;
        self.query = TextEdit::new(query.to_owned());
        self.target = None; self.remaining = 20; self.previous_len = usize::MAX; self.previous_before = None;
        self.active = !query.trim().is_empty();
        self.status = if self.active { "Finding a published message matching these words…" } else { "" }.into();
    }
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
        if let Some(message) = s.messages.iter().rev().find(|m| matches(&m.body, &s.navigation.query.text)) {
            s.navigation.target = Some(message.id.clone());
            s.navigation.status = "Matching published message · highlighted below".into();
            s.navigation.active = false;
            s.away = true;
            tx.scroll_into_view(message.id.clone());
            return true;
        }
        if s.before.is_none() {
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
