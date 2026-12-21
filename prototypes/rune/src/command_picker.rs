use crate::{State, client, session_controls as controls};
use rune::{Align, El, Latest, ScrollSpec, Side, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use serde::Deserialize;
#[derive(Clone, Deserialize)] pub struct Entry { pub kind: String, pub name: String, #[serde(default)] pub description: Option<String> }
#[derive(Deserialize)] struct Catalog { entries: Vec<Entry> }
pub struct Picker { pub worker: Latest<(u64, Result<Vec<Entry>, String>)>, pub entries: Vec<Entry>, pub open: bool, pub inline: bool, pub loaded: bool, pub error: Option<String>, loading: bool, thread: Option<String>, query: TextEdit, observed_query: String, next: f64, selected: usize, dismissed: Option<String>, inline_focused: bool }
impl Picker { pub fn new() -> Self { Self { worker: Latest::default(), entries: vec![], open: false, inline: false, loaded: false, error: None, loading: false, thread: None, query: TextEdit::new(""), observed_query: String::new(), next: 0.0, selected: 0, dismissed: None, inline_focused: false } } }
pub fn model_control(name: &str) -> bool { ["models", "model", "thinking", "variants", "effort", "model-variant"].contains(&name) }
pub fn spelling(entry: &Entry, entries: &[Entry]) -> String {
    if entry.kind == "skill" { format!("/{}-skill", entry.name) }
    else if entry.kind == "command" && (["command", "skill", "rename"].contains(&entry.name.as_str()) || model_control(&entry.name) || entries.iter().any(|other| other.kind == "skill" && format!("{}-skill", other.name) == entry.name)) { format!("/command {}", entry.name) }
    else { format!("/{}", entry.name) }
}
pub fn parse(value: &str, entries: &[Entry]) -> Option<(Entry, String)> {
    let value = value.trim_start();
    for kind in ["command", "skill"] {
        if let Some(rest) = value.strip_prefix(&format!("/{kind} ")) {
            let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            return entries.iter().find(|entry| entry.kind == kind && entry.name == name).map(|entry| (entry.clone(), args.trim_start().into()));
        }
    }
    entries.iter().filter_map(|entry| { let prefix = spelling(entry, entries); let rest = value.strip_prefix(&prefix)?;
        (rest.is_empty() || rest.starts_with([' ', '\n'])).then(|| (entry.clone(), rest.trim_start().to_owned(), prefix.len())) })
        .max_by_key(|(_, _, len)| *len).map(|(entry, args, _)| (entry, args))
}
pub(crate) fn refresh(s: &mut State) {
    let Some(thread) = s.draft_key().cloned() else { return; }; if !catalog_supported(s) || s.commands.loading { return; }
    let path = if let Some(id) = thread.strip_prefix("project:") { format!("/api/chat/projects/{id}/catalog") } else { format!("/api/chat/threads/{thread}/catalog") };
    s.commands.loading = true; s.commands.error = None;
    s.commands.worker.request((s.port, path, s.generation), |(port, path, generation)| (generation, client::get(port, &path)
        .and_then(|value| serde_json::from_value::<Catalog>(value).map(|catalog| catalog.entries.into_iter().filter(|e| !e.name.is_empty() && !e.name.contains(char::is_whitespace) && (["command", "skill"].contains(&e.kind.as_str()) || e.kind == "control" && (model_control(&e.name) || e.name == "rename"))).collect()).map_err(|e| e.to_string()))));
}
pub fn poll(s: &mut State, now: f64) -> bool {
    let mut changed = false;
    if s.commands.query.text != s.commands.observed_query { s.commands.observed_query = s.commands.query.text.clone(); s.commands.selected = 0; changed = true; }
    if s.commands.thread.as_ref() != s.draft_key() { s.commands.thread = s.draft_key().cloned(); s.commands.entries.clear(); s.commands.open = false; s.commands.inline = false; s.commands.dismissed = None; s.commands.loading = false; s.commands.loaded = false; s.commands.error = None; changed = true; }
    if let Some((generation, result)) = s.commands.worker.take() { if generation == s.generation {
        s.commands.loading = false; s.commands.next = now + 30.0; changed = true;
        match result { Ok(mut entries) => {
            if s.thread.is_some() && s.controls.supports("model-controls") { for name in ["models", "model", "thinking", "variants", "effort", "model-variant"] {
                if !entries.iter().any(|entry| entry.kind == "control" && entry.name == name) { entries.push(Entry { kind: "control".into(), name: name.into(), description: Some("Switch the session model or thinking effort".into()) }); }
            } }
            s.commands.entries = entries; s.commands.loaded = true; s.commands.error = None;
        }, Err(error) => s.commands.error = Some(error) }
    } }
    if s.draft_key().is_some() && catalog_supported(s) && !s.commands.loading && ((!s.commands.loaded && s.commands.error.is_none()) || now >= s.commands.next && s.commands.loaded) { refresh(s); }
    if s.commands.loaded && crate::rename::available(s) && !s.commands.entries.iter().any(|entry| entry.kind == "control" && entry.name == "rename") {
        s.commands.entries.push(Entry { kind: "control".into(), name: "rename".into(), description: Some("Rename the linked session and Discord thread without prompting an agent".into()) }); changed = true;
    }
    let candidate = s.draft_key().and_then(|thread| s.composer.drafts.get(thread)).filter(|draft|
        (s.composer.focused || s.commands.inline && s.commands.inline_focused) && !s.models.open && !s.preview.open && !s.project_browser.open && !s.rename.open && s.shell.popup.is_none() && s.controls.stop_thread.is_none()
        && !s.replay_mode && catalog_supported(s) && draft.text.anchor == draft.text.focus
        && draft.text.focus == draft.text.text.len() && inline_candidate(&draft.text.text, &s.commands.entries))
        .map(|draft| draft.text.text.clone());
    if s.commands.dismissed.as_ref().is_some_and(|dismissed| s.draft_key().and_then(|thread| s.composer.drafts.get(thread)).is_none_or(|draft| &draft.text.text != dismissed)) { s.commands.dismissed = None; }
    if s.commands.inline && candidate.is_none() { s.commands.inline = false; s.commands.open = false; changed = true; }
    if (!s.commands.open || s.commands.inline) && let Some(query) = candidate {
        if s.commands.dismissed.as_ref() != Some(&query) {
            if !s.commands.open || s.commands.query.text != query { s.commands.observed_query = query.clone(); s.commands.query = TextEdit::new(query); s.commands.selected = 0; changed = true; }
            s.commands.inline = true; s.commands.open = true;
        }
    }
    changed
}
fn inline_candidate(value: &str, entries: &[Entry]) -> bool {
    value.starts_with('/') && !value.contains(['\n', '\r'])
        && !(parse(value, entries).is_some() && value[1..].contains(char::is_whitespace))
}
pub fn inline_key(s: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    if !s.commands.open || !s.commands.inline || event.mods.cmd || event.mods.ctrl || event.mods.alt { return false; }
    let hits = matches(s); let count = hits.len().min(100);
    match event.key {
        rune::Key::Escape => { s.commands.dismissed = Some(s.commands.query.text.clone()); s.commands.open = false; s.commands.inline = false; return true; }
        rune::Key::Down if count > 0 => s.commands.selected = (s.commands.selected + 1) % count,
        rune::Key::Up if count > 0 => s.commands.selected = (s.commands.selected + count - 1) % count,
        rune::Key::Enter | rune::Key::Tab if count > 0 && !event.mods.shift && !s.commands.loading => { choose(s, hits[s.commands.selected.min(count - 1)], tx); return true; }
        _ => return false,
    }
    tx.scroll_into_view(format!("command-option-{}", hits[s.commands.selected])); true
}
pub fn active_option(s: &State) -> String { matches(s).get(s.commands.selected).map_or(String::new(), |i| format!("command-option-{i}")) }
pub(crate) fn available(s: &State, entry: &Entry) -> bool {
    entry.kind != "control" || s.thread.is_some() && if entry.name == "rename" {
        crate::rename::available(s)
    } else { s.controls.supports("model-controls") }
}
fn matches(s: &State) -> Vec<usize> {
    let needle = s.commands.query.text.trim_start_matches('/').to_lowercase();
    let mut matches: Vec<_> = s.commands.entries.iter().enumerate().filter(|(_, e)| available(s,e))
        .filter_map(|(i, e)| { let name = spelling(e, &s.commands.entries).to_lowercase(); let description = e.description.as_deref().unwrap_or("").to_lowercase();
            if name.trim_start_matches('/').starts_with(&needle) { Some((i, 0)) } else if name.contains(&needle) { Some((i, 1)) } else if description.contains(&needle) { Some((i, 2)) }
            else { let mut letters = needle.chars().peekable(); for c in name.chars() { if letters.peek() == Some(&c) { letters.next(); } } letters.peek().is_none().then_some((i, 3)) } }).collect();
    matches.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| s.commands.entries[a.0].name.cmp(&s.commands.entries[b.0].name))); matches.into_iter().map(|(i, _)| i).collect()
}
fn choose(s: &mut State, i: usize, tx: &mut Tx) {
    let Some(entry) = s.commands.entries.get(i) else { return; }; let prefix = format!("{} ", spelling(entry, &s.commands.entries));
    if let Some(thread) = s.draft_key().cloned() {
        let current = s.composer.drafts.get(&thread).map_or("", |draft| draft.text.text.as_str());
        let args = parse(current, &s.commands.entries).map(|(_, args)| args).unwrap_or_else(|| if current.trim_start().starts_with('/') { current.trim_start().split_once(char::is_whitespace).map_or("", |(_, rest)| rest).into() } else { current.into() });
        s.composer.drafts.entry(thread.clone()).or_default().text = TextEdit::new(format!("{prefix}{args}")); s.commands.open = false; s.commands.inline = false; tx.focus(format!("composer-{thread}"), true);
    }
}
pub(crate) fn catalog_supported(s: &State) -> bool { s.controls.supports(if s.project_draft.is_some() { "project-catalog" } else { "catalog" }) }
pub(crate) fn category(entry: &Entry) -> &'static str {
    if entry.kind=="control" {"Session control"} else if entry.kind=="skill" {"Skill"}
    else if entry.name.contains(':') {"MCP prompt"} else {"Command"}
}
pub fn modal(s: &State) -> El {
    if !s.commands.open { return el(); } let t = s.preferences.theme(); let mut options = col().key("command-options").role("listbox").label("Available commands and skills").w_full().max_h(330.0).min_h(0.0).scroll(ScrollSpec::default()).gap(4.0);
    if let Some(error) = &s.commands.error { options = options.child(text(error.clone()).role("alert").font(TextStyle::new(11.0, 400.0)).color(t.danger).w_full().wrap()).child(controls::button(s, "command-retry", "Retry catalog", |s, _| refresh(s))); }
    else if s.commands.loading { options = options.child(text("Loading commands and skills…").role("status").font(TextStyle::new(11.0, 400.0)).color(t.subtle)); }
    else { let hits = matches(s); if hits.is_empty() { options = options.child(text("No matching commands or skills.").font(TextStyle::new(11.0, 400.0)).color(t.subtle)); }
        for (position, i) in hits.into_iter().take(100).enumerate() { let entry = &s.commands.entries[i]; let label = spelling(entry, &s.commands.entries);
            if s.commands.inline {
                let category=category(entry);
                options=options.child(col().key(format!("command-option-{i}")).role("option").label(&label).a11y_selected(position==s.commands.selected).focusable(false).w_full().padding(9.0).gap(4.0).radius(6.0).hover_fill(t.row).fill(if position==s.commands.selected{t.row}else{t.surface}).border(if position==s.commands.selected{1.0}else{0.0},t.rule)
                    .child(row().w_full().gap(8.0).center_y().child(text(label).font(TextStyle::new(12.0,700.0).lh(18.6)).color(t.text).grow(1.0).min_w(0.0).truncate()).child(text(category).font(TextStyle::new(10.0,400.0).lh(15.5)).color(t.subtle)))
                    .child(text(entry.description.as_deref().unwrap_or("No description provided.")).font(TextStyle::new(10.0,400.0).lh(15.5)).color(t.subtle).w_full().truncate())
                    .on_hover(move|s:&mut State|s.commands.selected=position).on_press(move|s:&mut State,tx:&mut Tx|choose(s,i,tx)));
                continue;
            }
            options = options.child(col().key(format!("command-option-{i}")).role("option").label(&label).a11y_selected(position == s.commands.selected).focusable(true).w_full().min_h(48.0).padding(10.0).gap(4.0).radius(8.0).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink).fill(if position == s.commands.selected { t.row } else { t.surface })
                .child(text(label).font(TextStyle::new(12.0, 500.0)).color(t.ink).w_full().wrap())
                .child(text(format!("{} · {}", entry.kind, entry.description.as_deref().unwrap_or(""))).font(TextStyle::new(10.0, 400.0)).color(t.subtle).w_full().wrap())
                .on_press(move |s: &mut State, tx: &mut Tx| choose(s, i, tx)));
        }
    }
    if s.commands.inline {
        return col().key("inline-slash-picker").w_full().max_h(360.0).padding(7.0).mb(8.0).radius(10.0).fill(t.surface).border(1.0, t.rule)
            .on_focus_within_change(|s: &mut State, focused, _| s.commands.inline_focused = focused)
            .child(row().w_full().padding(8.0).gap(12.0).center_y().child(text("Commands, skills & MCP prompts").font(TextStyle::new(11.0,400.0).lh(17.05).tracking(0.4)).color(t.subtle).grow(1.0).min_w(0.0).wrap()).child(text("↑ ↓ · Tab / Enter select · Esc close").font(TextStyle::new(10.0,400.0).lh(15.5)).color(t.subtle)))
            .child(options.gap(0.0).max_h(313.0));
    }
    col().key("command-picker-dialog").role("dialog").label("Commands and skills").w(520.0).max_h(430.0).padding(12.0).gap(10.0).radius(12.0).fill(t.surface).border(1.0, t.rule)
        .anchored_fit("composer-box", Side::Top, Align::Start, 8.0).focus_return(s.draft_key().map_or(String::new(), |thread| format!("composer-{thread}")))
        .modal_tx(true, |s: &mut State, _: &mut Tx| s.commands.open = false)
        .child(text_input(&s.commands.query, TextStyle::new(12.0, 400.0)).key("command-query").label("Find a command or skill").placeholder("Search commands and skills…", t.subtle).color(t.text).w_full().h(36.0).padding(8.0).radius(6.0).fill(t.row).focus_ring(2.0, 2.0, t.ink).single_line().on_edit(|s: &mut State| &mut s.commands.query)
            .on_input_key(|s: &mut State, event: &rune::KeyEvent, tx| {
                let hits = matches(s); if hits.is_empty() { return false; }
                match event.key { rune::Key::Down => s.commands.selected = (s.commands.selected + 1).min(hits.len().min(100) - 1), rune::Key::Up => s.commands.selected = s.commands.selected.saturating_sub(1), _ => return false }
                tx.scroll_into_view(format!("command-option-{}", hits[s.commands.selected])); true
            })
            .on_submit(|s: &mut State, tx: &mut Tx| { if let Some(i) = matches(s).get(s.commands.selected) { choose(s, *i, tx); } }))
        .child(options).child(controls::button(s, "command-cancel", "Cancel", |s, _| s.commands.open = false))
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn inline_activation_does_not_capture_embedded_slashes_multiline_or_completed_invocation_arguments() {
        let entries = vec![Entry { kind: "command".into(), name: "tests".into(), description: None }];
        assert!(inline_candidate("/", &entries)); assert!(inline_candidate("/tes", &entries));
        assert!(!inline_candidate("notes /tes", &entries)); assert!(!inline_candidate("/tests\nmore", &entries));
        assert!(!inline_candidate("/tests arguments", &entries)); assert!(!inline_candidate("/tests ", &entries));
    }
    #[test] fn explicit_names_disambiguate_commands_skills_and_model_controls() {
        let entries = vec![Entry { kind: "command".into(), name: "models".into(), description: None }, Entry { kind: "skill".into(), name: "review".into(), description: None }, Entry { kind: "command".into(), name: "review-skill".into(), description: None }];
        assert_eq!(spelling(&entries[0], &entries), "/command models");
        assert_eq!(parse("/review-skill check this", &entries).unwrap().0.kind, "skill");
        assert_eq!(parse("/command review-skill args", &entries).unwrap().0.kind, "command");
        assert!(parse("/review-skills", &entries).is_none());
    }
}
