//! Rename is a real session metadata action, never an agent command/prompt.
use crate::{State, client::{self, Session}, dialogs};
use rune::{El, Latest, TextEdit, TextStyle, Tx, el, row, text, text_input};
const SESSION_PATH: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC.remove(b'_').remove(b'-').remove(b'.').remove(b'~').remove(b'!').remove(b'\'').remove(b'(').remove(b')').remove(b'*');

pub struct Rename {
    pub open: bool, pub worker: Latest<(String, String, Result<(), String>)>,
    target: Option<Session>, title: TextEdit, saving: bool, checking: bool,
    uncertain: bool, error: Option<String>, invocation: Option<String>,
    pub from_sidebar: bool, keyboard_save: bool,
}
impl Rename { pub fn new() -> Self { Self { open: false, worker: Latest::default(), target: None, title: TextEdit::new(""), saving: false, checking: false, uncertain: false, error: None, invocation: None, from_sidebar: false, keyboard_save: false } } }
fn return_target(s: &State) -> Option<String> {
    // Inventory refreshes can reorder the flat row keys while the dialog is open.
    if s.rename.from_sidebar && let Some(target) = &s.rename.target
        && let Some(flat) = s.projects.iter().flat_map(|p| &p.sessions).position(|item| item.id == target.id) {
        return Some(format!("thread-{flat}"));
    }
    s.thread.as_ref().map(|thread| format!("composer-{thread}"))
}
fn selected(s: &State) -> Option<&Session> {
    s.projects.iter().flat_map(|p| &p.sessions).find(|session| session.thread_id == s.thread && !session.id.is_empty())
}
pub fn available(s: &State) -> bool { !s.demo && !s.replay_mode && s.chat_header.connected() && selected(s).is_some() }
pub fn available_for(s: &State, session: &Session) -> bool {
    !s.demo && !s.replay_mode && s.chat_header.connected() && !session.id.is_empty() && session.thread_id.is_some()
        && s.projects.iter().flat_map(|p| &p.sessions).any(|item| item.id == session.id && item.thread_id == session.thread_id)
}
pub fn open(s: &mut State, target: &Session, tx: &mut Tx) {
    if !available_for(s, target) || s.rename.saving { return; }
    let Some(session) = s.projects.iter().flat_map(|p| &p.sessions).find(|item| item.id == target.id).cloned() else { return; };
    s.rename.title = TextEdit::new(session.title.clone()); s.rename.target = Some(session);
    s.rename.title.set_selection(0,s.rename.title.text.len());
    s.rename.open = true; s.rename.uncertain = false; s.rename.checking = false; s.rename.error = None; s.rename.invocation = None;
    s.rename.from_sidebar = false;
    s.commands.open = false; tx.focus("rename-title", true);
}
pub fn open_invocation(s: &mut State, arguments: &str) {
    if !available(s) || s.rename.saving { s.composer.error = Some("Refresh connected session metadata before renaming this conversation.".into()); return; }
    let Some(session) = selected(s).cloned() else { return; };
    s.rename.from_sidebar = false;
    s.rename.invocation = s.thread.as_ref().and_then(|id| s.composer.drafts.get(id)).map(|draft| draft.text.text.clone());
    s.rename.title = TextEdit::new(if arguments.trim().is_empty() { session.title.clone() } else { arguments.trim().into() });
    s.rename.title.set_selection(0,s.rename.title.text.len());
    s.rename.target = Some(session); s.rename.open = true; s.rename.uncertain = false; s.rename.checking = false; s.rename.error = None; s.commands.open = false;
}
fn valid(value: &str) -> bool {
    let value = value.trim(); (1..=100).contains(&value.encode_utf16().count()) && !value.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}')
}
fn save(s: &mut State, keyboard: bool) {
    if s.rename.saving || s.rename.checking || s.rename.uncertain || !s.rename.open || s.demo { return; }
    if !valid(&s.rename.title.text) { s.rename.error = Some("Enter a single-line name of 1–100 characters.".into()); return; }
    let Some(target) = &s.rename.target else { return; };
    let id = target.id.clone(); let title = s.rename.title.text.trim().to_owned();
    s.rename.keyboard_save = keyboard;
    s.rename.saving = true; s.rename.error = None;
    s.rename.worker.request((s.port, id, title), |(port, id, title)| {
        // The session endpoint matches the inventory ID literally (unlike URL
        // parsers that decode path params). Preserve encodeURIComponent's safe
        // ID characters, notably OpenCode's `ses_` prefix.
        let encoded = percent_encoding::percent_encode(id.as_bytes(), SESSION_PATH);
        let result = client::post(port, &format!("/api/sessions/{encoded}/rename"), &serde_json::json!({ "title": title }))
            .and_then(|value| if value["title"].as_str() == Some(&title) { Ok(()) } else { Err("Unexpected rename acknowledgement".into()) });
        (id, title, result)
    });
}
pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    let mut changed = false;
    if s.rename.checking && !s.inventory_busy {
        s.rename.checking = false; changed = true;
        if s.chat_header.connected() && let Some(target) = &s.rename.target
            && let Some(session) = s.projects.iter().flat_map(|p| &p.sessions).find(|session| session.id == target.id) {
            s.rename.uncertain = false;
            s.rename.error = Some(format!("Current published name: {}. Verify the linked Discord name too before explicitly saving again.", session.title));
        } else { s.rename.error = Some("Could not check the current name. Reconnect and refresh before retrying.".into()); }
    }
    if let Some((id, title, result)) = s.rename.worker.take() {
        s.rename.saving = false; changed = true;
        match result {
            Ok(()) => {
                for session in s.projects.iter_mut().flat_map(|p| &mut p.sessions).filter(|session| session.id == id) { session.title = title.clone(); }
                if let Some(target) = &s.rename.target {
                    if s.thread == target.thread_id { s.title = title.clone(); if s.detached { tx.set_title(format!("{title} · ThreadDeck Rust")); } }
                    if let Some(thread) = &target.thread_id && let Some(invocation) = &s.rename.invocation
                        && s.composer.drafts.get(thread).is_some_and(|draft| &draft.text.text == invocation && draft.files.is_empty()) {
                        match s.draft_store.consume(thread) {
                            Ok(()) => { s.composer.drafts.entry(thread.clone()).or_default().text = TextEdit::new(""); }
                            Err(error) => s.composer.error = Some(format!("Renamed, but the invocation draft was kept: {error}")),
                        }
                    }
                }
                s.retention.inventory_changed();
                s.finder.reindex(&s.projects); s.rename.open = false; s.controls.status = Some("Conversation renamed".into());
                crate::refresh(s);
                if let Some(key) = return_target(s) { tx.focus(key, s.rename.keyboard_save); }
            }
            Err(error) => { s.rename.uncertain = true; s.rename.error = Some(format!("Rename could not be confirmed: {error}. The name may already have changed. Check the current name before retrying; no automatic retry will run.")); crate::refresh(s); }
        }
    }
    changed
}
pub fn modal(s: &State) -> El {
    if !s.rename.open { return el(); } let t = s.preferences.theme(); let r = &s.rename; let font = TextStyle::new(12.0, 400.0).lh(20.0);
    let mut body = dialogs::frame(s,"rename-panel",440.0).padding(23.0)
        .child(text("Rename conversation").font(dialogs::font(16.0)).color(t.text).mb(12.0))
        .child(text("Changes the session title and linked Discord thread name.").font(TextStyle::new(12.0,400.0).lh(19.2)).color(t.muted).w_full().wrap().mb(18.0))
        .child(text("Name").font(dialogs::font(12.0)).color(t.text).mb(8.0))
        .child(text_input(&r.title, dialogs::font(15.0)).key("rename-title").label("Conversation name · 1–100 characters").single_line().color(t.text).w_full().h(40.0).px(12.0).py(8.0).radius(8.0).fill(t.surface).border(1.0,t.rule).focus_ring(1.0,-1.0,crate::appearance::mix(t.surface,t.text,0.84))
            .disabled(r.saving || r.checking).invalid(!valid(&r.title.text)).described_by(if r.error.is_some() { "rename-error" } else { "" })
            .on_edit(|s: &mut State| &mut s.rename.title).on_submit(|s: &mut State, _: &mut Tx| save(s, true)));
    if let Some(error) = &r.error { body = body.child(text(error).key("rename-error").role("alert").font(font).color(t.danger).w_full().wrap().mt(12.0)); }
    if r.uncertain { body = body.child(dialogs::action(s, "rename-check", if r.checking { "Checking…" } else { "Check current name" },false,false, |s, _| { s.rename.checking = true; crate::refresh(s); }).disabled(r.saving || r.checking)); }
    body = body.child(row().w_full().justify_end().gap(8.0).mt(20.0)
        .child(dialogs::action(s, "rename-cancel", "Cancel",false,false, |s, _| s.rename.open = false).disabled(r.saving || r.checking))
        .child(dialogs::action(s, "rename-save", if r.saving { "Saving…" } else { "Save" },true,false, |s, tx| save(s, tx.focus_visible())).disabled(r.saving || r.checking || r.uncertain || !valid(&r.title.text))));
    dialogs::overlay("rename-dialog","Rename conversation",return_target(s).unwrap_or_default(),|s, _| { if !s.rename.saving && !s.rename.checking { s.rename.open = false; } }).child(body)
}
#[cfg(test)] mod tests {
    #[test]
    fn sidebar_rename_returns_focus_with_a_ring_only_for_keyboard() {
        for keyboard in [false, true] {
            let mut s = crate::initial();
            s.demo = true;
            let session = crate::client::Session {
                id: "rename".into(), title: "Rename fixture".into(), thread_id: Some("100000000000000001".into()),
                guild_id: None, status: "working".into(), updated_at: 1, response_at: None, agent_count: 1,
            };
            s.projects = vec![crate::client::Project { id: "100000000000000010".into(), name: "ThreadDeck".into(), sessions: vec![session.clone()] }];
            s.rename.target = Some(session);
            s.rename.from_sidebar = true;
            s.rename.open = true;
            let mut rt = rune::Runtime::new(s, |s, _| rune::el().w_full().h_full()
                .child(crate::shell::browser(s)).child(super::modal(s)), (800.0, 740.0), rune::Env::new(true, 1.0));
            rt.frame(0.0);
            rt.update(|_, tx| tx.focus("rename-title", true));
            rt.frame(0.0);
            if keyboard {
                rt.key(rune::Key::Escape.into());
            } else {
                let (x, y) = rt.find("rename-cancel").unwrap();
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
            }
            rt.frame(0.0);
            assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("thread-0") && e.focused && e.focus_visible == keyboard));
        }
    }
    #[test]fn rename_presentation_matches_electron_width_and_name_field(){
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;s.rename.open=true;s.rename.title=rune::TextEdit::new("Dialog fixture");
        let mut rt=rune::Runtime::new(s,crate::ui::view,(1440.0,940.0),rune::Env::new(true,1.0));rt.frame(0.0);
        let panel=rt.presented("rename-panel").unwrap().0;assert_eq!(panel[0],500.0);assert_eq!(panel[2],440.0);assert!((242.0..267.0).contains(&panel[3]),"{panel:?}");
        assert_eq!(rt.presented("rename-title").unwrap().0[3],40.0);
        rt.update(|_,tx|tx.focus("rename-title",true));rt.frame(0.0);rt.key(rune::Key::Escape.into());rt.frame(0.0);assert!(!rt.state.rename.open);assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn session_path_preserves_the_real_inventory_id_prefix() {
        assert_eq!(percent_encoding::percent_encode(b"ses_fixture", super::SESSION_PATH).to_string(), "ses_fixture");
    }
    #[test] fn title_validation_matches_server_utf16_and_single_line_contract() {
        assert!(super::valid(" --help ")); assert!(super::valid(&"😀".repeat(50)));
        assert!(!super::valid(&"😀".repeat(51))); assert!(!super::valid("two\nnames")); assert!(!super::valid("\u{7f}")); assert!(!super::valid("  "));
    }
}
