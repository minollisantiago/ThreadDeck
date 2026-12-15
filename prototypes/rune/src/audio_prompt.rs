//! Audio intent is distinct from an ordinary uploaded attachment. The bridge
//! performs transcription only after explicit Send/Queue with audioPrompt:true.
use crate::{State, composer::File};

pub fn supported(name: &str) -> bool {
    ["ogg", "oga", "opus", "mp3", "wav", "m4a", "webm", "flac"].contains(&name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str())
}

pub fn problem(text: &str, files: &[File], capable: bool) -> Option<String> {
    let selected: Vec<_> = files.iter().filter(|file| file.audio_prompt).collect();
    if selected.is_empty() { return None; }
    if !capable { return Some("This bridge does not support audio prompts. Reconnect or uncheck Audio prompt to send an ordinary attachment.".into()); }
    if selected.len() > 1 { return Some("Choose exactly one audio prompt.".into()); }
    if !supported(&selected[0].name) { return Some("Audio prompt has an unsupported filename. Reattach supported audio or uncheck Audio prompt.".into()); }
    if text.trim_start().starts_with('/') { return Some("Audio prompts cannot invoke commands or skills. Remove the slash invocation or uncheck Audio prompt.".into()); }
    None
}

pub fn toggle(s: &mut State, id: &str) {
    let Some(key) = s.draft_key().cloned() else { return; };
    if s.demo || s.replay_mode || s.composer_stale() || s.composer.blocked(&key) || s.draft_store.problem(&key).is_some() { return; }
    let capable = s.controls.supports("audio-prompt");
    let Some(draft) = s.composer.drafts.get_mut(&key) else { return; };
    let Some(file) = draft.files.iter().find(|file| file.id == id) else { return; };
    let selected = !file.audio_prompt;
    if selected && (!capable || !supported(&file.name)) { return; }
    for file in &mut draft.files { file.audio_prompt = selected && file.id == id; }
    s.composer.error = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(name: &str, audio: bool) -> File { File { id: uuid::Uuid::new_v4().to_string(), name: name.into(), available: true, audio_prompt: audio, size:None } }
    #[test] fn audio_requires_both_intent_and_capability_and_cannot_invoke() {
        let files = vec![file("voice.OGG", true)];
        assert!(problem("", &files, true).is_none()); assert!(problem("A note", &files, true).is_none());
        assert!(problem("", &files, false).unwrap().contains("does not support"));
        assert!(problem(" \n /plan", &files, true).unwrap().contains("cannot invoke"));
        assert!(problem("", &[file("a.wav", true), file("b.ogg", true)], true).unwrap().contains("exactly one"));
        assert!(problem("", &[file("document.html", true)], true).unwrap().contains("unsupported"));
        assert!(problem("/plan", &[file("a.wav", false)], false).is_none());
    }
    #[test] fn upload_wire_metadata_and_old_drafts_remain_distinct() {
        let old: File = serde_json::from_value(serde_json::json!({"id":"old","name":"voice.ogg","available":false})).unwrap();
        assert!(!old.audio_prompt); assert!(!old.available);
        let selected = file("voice.ogg", true);
        let value = serde_json::to_value(&selected).unwrap(); assert_eq!(value["audioPrompt"], true);
        let loaded: File = serde_json::from_value(value).unwrap(); assert!(loaded.audio_prompt);
        let wire = selected.submission(); assert_eq!(wire["audioPrompt"], true); assert!(wire.get("available").is_none());
        let plain = file("voice.ogg", false).submission(); assert!(plain.get("audioPrompt").is_none());
        for name in ["a.ogg", "a.oga", "a.opus", "a.mp3", "a.wav", "a.m4a", "a.webm", "a.flac"] { assert!(supported(name)); }
        assert!(!supported("a.ogg.html")); assert!(!supported("a.mp4"));
    }
}
