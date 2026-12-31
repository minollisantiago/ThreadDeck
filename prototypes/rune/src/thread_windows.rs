//! Shared process-local thread-window ownership, never arbitrary URLs/options.
use crate::{State, client::Session};
use rune::{AppHandle, PopupItem, PopupMenu, Tx, WindowHandle};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
pub struct Window { pub handle: WindowHandle, app: AppHandle<State> }
pub type Registry = Rc<RefCell<HashMap<String, Window>>>;
pub fn poll(s: &mut State) -> bool {
    let mut changed = false; let mut windows = s.windows.borrow_mut();
    for window in windows.values() { if let Some(error) = window.handle.failure() { s.chat_header.open_error = Some(format!("Could not open thread window: {error}")); changed = true; } }
    windows.retain(|_, window| !window.handle.is_closed()); changed
}
pub fn open(s: &mut State, session: Session) {
    let Some(thread) = session.thread_id.as_ref().filter(|id| crate::identity::valid_id(id)).cloned() else { return; };
    if s.demo || s.replay_mode { return; }
    if let Some(window) = s.windows.borrow().get(&thread).filter(|window| !window.handle.is_closed()) {
        // Supported Rune show/focus restores minimized windows and preserves
        // Windows restore-to-maximized state. No native-handle manipulation.
        window.app.update(move |s, tx| if s.thread != session.thread_id { crate::open_thread(s, session, tx); });
        window.handle.show(); window.handle.focus(); return;
    }
    if !crate::draft_store::flush(s) { s.chat_header.open_error = Some("Resolve draft storage errors before opening another window.".into()); return; }
    let port = s.port; let registry = s.windows.clone(); let desktop = s.desktop.clone(); let later = s.later.clone(); let manual = s.manual_unread.clone();
    let placement_key = format!("thread-{thread}"); let child_key = placement_key.clone();
    let app = crate::window_state::restore(crate::application(true), &placement_key, &rune::displays()).init(move || {
        let mut child = crate::initial(); child.port = port; child.detached = true;
        child.inventory = crate::live_snapshot::Subscription::new(port, child.demo);
        child.windows = registry; child.desktop = desktop; child.later = later; child.manual_unread = manual; child.pending_thread = Some(session);
        child.window_state = crate::window_state::Store::new(child_key); child
    });
    let app_handle = app.handle();
    let handle = rune::open_window(rune::WindowSpec::from_app(format!("thread-{thread}"), app));
    s.windows.borrow_mut().insert(thread, Window { handle, app: app_handle });
}
pub fn menu(s: &mut State, session: Session, anchor: String, tx: &mut Tx) {
    if s.demo || s.replay_mode || session.thread_id.as_ref().is_none_or(|id| !crate::identity::valid_id(id)) { return; }
    let id = session.thread_id.clone().unwrap(); let saved = crate::later::contains(s, &id);
    let menu = PopupMenu::new().item(PopupItem::new("new-window", "Open thread in a separate window"))
        .item(PopupItem::new("later", if saved { "Remove from Later" } else { "Save for later" }))
        .item(PopupItem::new("mark-read", "Mark as read").enabled(crate::catch_up::unread(s, &session)))
        .item(PopupItem::new("mark-unread", "Mark as unread").enabled(!crate::catch_up::unread(s, &session)));
    let discord = session.guild_id.as_ref().filter(|guild| crate::identity::valid_id(guild))
        .map(|guild| format!("https://discord.com/channels/{guild}/{id}"));
    let menu = if discord.is_some() { menu.item(PopupItem::new("discord", "Open in Discord")) } else { menu };
    tx.popup_menu(menu, anchor, move |s: &mut State, picked, tx| { match picked {
        Some("discord") => if let Some(url) = discord {
            if let Err(error) = tx.open_url_redacted(&url) { s.shell.error = Some(error.to_string()); }
        },
        Some("new-window") => open(s, session), Some("later") => crate::later::toggle(s, &id),
        Some("mark-read") => crate::read_actions::mark(s, &session, false), Some("mark-unread") => crate::read_actions::mark(s, &session, true), _ => {}
    } });
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn invalid_thread_metadata_cannot_open_windows_or_consume_drafts() {
        let mut state = crate::initial(); state.demo = false; state.replay_mode = false;
        let session = Session { id: String::new(), title: "Invalid".into(), thread_id: Some("file:///tmp/arbitrary".into()), guild_id: None, status: "idle".into(), updated_at: 0, response_at: None, agent_count: 0 };
        open(&mut state, session); assert!(state.windows.borrow().is_empty()); assert!(state.composer.drafts.is_empty());
    }
}
