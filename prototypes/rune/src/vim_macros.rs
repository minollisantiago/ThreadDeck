//! Ephemeral per-editor recordings. Keep typed keys separate from yank, search,
//! clipboard and Ex registers: text in a draft can never become a key stream.
use super::*;
use modalkit::{actions::MacroAction, editing::context::EditContext};
use std::collections::HashMap;

const MAX_KEYS: usize = 256;
const MAX_PLAYBACK: usize = 1024;

struct Recording {
    name: char,
    keys: Vec<TerminalKey>,
    rejected: bool,
}

#[derive(Default)]
pub(super) struct Macros {
    saved: HashMap<char, Vec<TerminalKey>>,
    current: Option<Recording>,
    last: Option<char>,
}

impl Macros {
    pub fn recording(&self) -> bool { self.current.as_ref().is_some_and(|r| !r.rejected) }

    pub fn indicator(&self) -> Option<String> {
        self.current.as_ref().map(|r| if r.rejected {
            "Macro discarded · q to stop".into()
        } else { format!("Recording @{}", r.name) })
    }

    pub fn reject(&mut self) {
        if let Some(r) = &mut self.current { r.rejected = true; }
    }

    pub fn cancel(&mut self) { self.current = None; }

    pub fn record(&mut self, key: TerminalKey) {
        if let Some(r) = &mut self.current && !r.rejected {
            // Allow one more key for the terminating q.
            if r.keys.len() > MAX_KEYS { r.rejected = true; } else { r.keys.push(key); }
        }
    }

    pub fn action(&mut self, action: MacroAction, ctx: &EditContext) -> Result<Vec<TerminalKey>, &'static str> {
        let (name, count) = match action {
            MacroAction::ToggleRecording(reg, style) => {
                if let Some(mut r) = self.current.take() {
                    r.keys.pop(); // Stop key, already consumed by the Vim grammar.
                    if r.rejected { return Err("Recording discarded. Macros support up to 256 local editing keys."); }
                    self.saved.insert(r.name, r.keys);
                } else {
                    let name = match ctx.resolve(&reg) {
                        Some(Register::Named(c @ 'a'..='z')) => c,
                        _ => '?',
                    };
                    let keys = if ctx.resolve(&style) == RegisterUpdateStyle::Append {
                        self.saved.get(&name).cloned().unwrap_or_default()
                    } else { vec![] };
                    self.current = Some(Recording { name, keys, rejected: name == '?' });
                    if name == '?' { return Err("Use a named macro register a–z. Press q to stop."); }
                }
                return Ok(vec![]);
            }
            MacroAction::Execute(reg, count) => {
                let Some(Register::Named(name)) = ctx.resolve(&reg) else { return Err("Only named local macros can be played."); };
                (name, ctx.resolve(&count))
            }
            MacroAction::Repeat(count) => (self.last.ok_or("No previous macro in this editor.")?, ctx.resolve(&count)),
            _ => return Err("Only recorded local macros can be played."),
        };
        if self.current.is_some() { return Err("Stop recording before playing a macro."); }
        let keys = self.saved.get(&name).filter(|k| !k.is_empty()).ok_or("No recording in this macro register.")?;
        if count > 100 || keys.len().saturating_mul(count) > MAX_PLAYBACK {
            return Err("Macro playback exceeds 100 repetitions or 1024 keys.");
        }
        self.last = Some(name);
        Ok(keys.repeat(count))
    }
}
