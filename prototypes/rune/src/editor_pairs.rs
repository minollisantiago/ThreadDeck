//! Expanded Markdown editor pairing. Only generated closers may be overtyped.
use rune::{Key, KeyEvent, TextEdit};

#[derive(Default)]
pub struct Pairs {
    draft: String,
    // Distances from the end stay stable as text is typed inside nested pairs.
    // No draft contents or pairing metadata are persisted.
    pending: Vec<(usize, char)>,
}

fn closing(open: char) -> Option<char> {
    match open {
        '(' => Some(')'), '[' => Some(']'), '{' => Some('}'),
        '\'' | '"' => Some(open), _ => None,
    }
}

fn word(c: char) -> bool { c.is_alphanumeric() || c == '_' }

impl Pairs {
    pub fn clear(&mut self) { self.pending.clear(); }

    pub fn key(&mut self, draft: &str, edit: &mut TextEdit, event: &KeyEvent) -> bool {
        if self.draft != draft || !edit.has_history() { self.clear(); }
        if edit.is_composing() || edit.has_display_transforms() || edit.carets().len() != 1 {
            self.clear();
            return false;
        }
        if event.mods.ctrl || event.mods.cmd || event.mods.logo || event.mods.alt {
            if matches!(event.key, Key::Command('z' | 'y'))
                || matches!(&event.key, Key::Text(t) if t.eq_ignore_ascii_case("z") || t.eq_ignore_ascii_case("y")) {
                self.clear();
            }
            return false;
        }
        let (a, b) = edit.range();
        let tail = &edit.text[b..];
        // Drop closers that were passed or removed, including by native edits.
        while let Some(&(distance, close)) = self.pending.last() {
            if let Some(i) = tail.len().checked_sub(distance)
                && tail.as_bytes()[i] == close as u8 && !tail[..i].contains('\n') { break; }
            self.pending.pop();
        }
        let prev = edit.text[..a].chars().next_back();
        let next = tail.chars().next();
        let typed = match &event.key {
            Key::Text(t) if t.len() == 1 => t.as_bytes()[0] as char,
            Key::Backspace if a == b && prev.and_then(closing).is_some_and(|c| next == Some(c)) => {
                // Like CodeMirror, Backspace also removes a pre-existing empty pair.
                if self.pending.last().is_some_and(|&(distance, _)| distance == tail.len()) {
                    self.pending.pop();
                }
                let mut text = edit.text.clone();
                text.replace_range(a-1..b+1, "");
                edit.replace_text_recorded(text);
                edit.set_caret(a-1);
                return true;
            }
            Key::Enter | Key::Escape | Key::Up | Key::Down => { self.clear(); return false; }
            _ => return false,
        };
        if a == b && next == Some(typed) && self.pending.last() == Some(&(tail.len(), typed)) {
            self.pending.pop();
            edit.set_caret(b+1);
            return true;
        }
        let Some(close) = closing(typed) else { return false; };
        if a == b {
            if typed == close {
                // Apostrophes inside words and quotes adjacent to a word stay literal.
                if prev.is_some_and(word) || next.is_some_and(word) || next == Some(typed) { return false; }
            } else if next.is_some_and(|c| !c.is_whitespace() && !")]}:;>".contains(c)) { return false; }
        }
        let (anchor, focus) = (edit.anchor, edit.focus);
        let distance = tail.len()+1;
        edit.insert(&format!("{typed}{}{close}", edit.selected()));
        edit.set_selection(anchor+1, focus+1);
        if self.draft != draft { self.draft = draft.to_owned(); }
        self.pending.push((distance, close));
        true
    }
}
