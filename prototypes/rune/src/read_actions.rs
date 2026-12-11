//! Manual unread is a separate local override, never a decreasing read receipt.
use crate::{State, client::Session};
use std::{cell::RefCell, collections::{HashMap, HashSet}, rc::Rc};
#[derive(Default)] pub struct Marks { pub ids: HashSet<String>, pub error: Option<String>, read: HashMap<String, u64> }
pub type Shared = Rc<RefCell<Marks>>;
pub fn new(demo: bool) -> Shared {
    let mut marks = Marks::default();
    if !demo { match crate::pins::read(&crate::appearance::state_directory().join("manual-unread.json")) {
        Ok(ids) => marks.ids = ids, Err(error) => marks.error = Some(format!("Manual unread unavailable: {error}"))
    } }
    Rc::new(RefCell::new(marks))
}
pub fn contains(s: &State, id: &str) -> bool { s.manual_unread.borrow().ids.contains(id) }
fn set(s: &mut State, id: &str, unread: bool) -> bool {
    if !crate::identity::valid_id(id) { return false; }
    let result = if s.demo {
        let mut ids = s.manual_unread.borrow().ids.clone(); if unread { ids.insert(id.into()); } else { ids.remove(id); } Ok(ids)
    } else { crate::pins::set(&crate::appearance::state_directory().join("manual-unread.json"), id, unread) };
    match result {
        Ok(ids) => { let mut marks = s.manual_unread.borrow_mut(); marks.ids = ids; marks.error = None; true },
        Err(error) => { s.manual_unread.borrow_mut().error = Some(format!("Could not save manual read state: {error}")); false }
    }
}
pub fn sync(s: &mut State) {
    if s.demo { return; }
    match crate::pins::read(&crate::appearance::state_directory().join("manual-unread.json")) {
        Ok(ids) => s.manual_unread.borrow_mut().ids = ids,
        Err(error) => s.manual_unread.borrow_mut().error = Some(format!("Manual unread unavailable: {error}"))
    }
}
pub fn poll(s: &mut State) -> bool {
    let ids = s.manual_unread.borrow().ids.clone();
    let mut changed = ids != s.manual_observed;
    if changed {
        if s.thread.as_ref().is_some_and(|id| ids.contains(id) && !s.manual_observed.contains(id)) { s.manual_read_allowed = false; }
        s.manual_observed = ids; crate::catch_up::sync(s);
    }
    let mut marks = s.manual_unread.borrow_mut();
    for (id, at) in &s.seen { marks.read.entry(id.clone()).and_modify(|old| *old = (*old).max(*at)).or_insert(*at); }
    for (id, at) in &marks.read { let old = s.seen.entry(id.clone()).or_default(); if *at > *old { *old = *at; changed = true; } }
    changed
}
// Reopening a conversation resumes automatic reading, but only the ordinary
// loaded/visible/fresh transcript evidence can actually clear its unread mark.
pub fn entering(s: &mut State) { s.manual_observed = s.manual_unread.borrow().ids.clone(); s.manual_read_allowed = true; }
pub fn mark(s: &mut State, session: &Session, unread: bool) {
    let Some(id) = &session.thread_id else { return; };
    if unread { set(s, id, true); return; }
    let before = s.seen.get(id).copied();
    if let Some(at) = session.response_at { s.seen.entry(id.clone()).and_modify(|old| *old = (*old).max(at)).or_insert(at); }
    if let Err(error) = crate::catch_up::flush_checked(s) {
        if let Some(at) = before { s.seen.insert(id.clone(), at); } else { s.seen.remove(id); }
        s.manual_unread.borrow_mut().error = Some(format!("Could not save read receipt: {error}")); return;
    }
    set(s, id, false);
}
pub fn many(s: &mut State, sessions: Vec<Session>, unread: bool) { for session in sessions { mark(s, &session, unread); } }
pub fn project_menu(s: &mut State, project: usize, anchor: String, tx: &mut rune::Tx) {
    if s.replay_mode { return; }
    let Some(project) = s.projects.get(project) else { return; }; let sessions = project.sessions.clone();
    let menu = rune::PopupMenu::new().item(rune::PopupItem::new("project-read", "Mark all project threads as read"))
        .item(rune::PopupItem::new("project-unread", "Mark all project threads as unread"));
    tx.popup_menu(menu, anchor, move |s: &mut State, picked, _| match picked {
        Some("project-read") => many(s, sessions, false), Some("project-unread") => many(s, sessions, true), _ => {}
    });
}
pub fn all(s: &mut State) { let sessions = s.projects.iter().flat_map(|p| p.sessions.clone()).collect(); many(s, sessions, false); }
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn manual_unread_does_not_reduce_receipts_and_only_explicit_reentry_resumes_reading() {
        let mut s = crate::initial(); s.demo = true; let id = "1580548865910898688".to_string(); s.thread = Some(id.clone()); s.seen.insert(id.clone(), 99);
        entering(&mut s); assert!(set(&mut s, &id, true)); poll(&mut s);
        assert!(!s.manual_read_allowed); assert_eq!(s.seen[&id], 99); assert!(contains(&s, &id));
        entering(&mut s); assert!(s.manual_read_allowed); assert!(set(&mut s, &id, false)); assert_eq!(s.seen[&id], 99);
    }
}
