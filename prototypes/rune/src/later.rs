//! Save for Later is a local bookmark, independent of unread and review state.
//! Share live state between native windows; reuse the locked single-key set
//! transaction used by pins so independent processes cannot overwrite each other.
use crate::{State, pins::Pins};
use std::{cell::RefCell, rc::Rc};
pub type Shared = Rc<RefCell<Pins>>;
pub fn new(demo: bool) -> Shared {
    let mut state = Pins::default();
    if !demo { match crate::pins::read(&crate::appearance::state_directory().join("later.json")) {
        Ok(ids) => state.ids = ids, Err(error) => state.error = Some(format!("Saved-for-later threads unavailable: {error}"))
    } }
    Rc::new(RefCell::new(state))
}
pub fn contains(s: &State, id: &str) -> bool { s.later.borrow().ids.contains(id) }
pub fn poll(s: &mut State) -> bool {
    let later = s.later.borrow();
    if later.ids == s.later_observed { return false; }
    s.later_observed = later.ids.clone(); true
}
pub fn sync(s: &mut State) {
    if s.demo { return; }
    match crate::pins::read(&crate::appearance::state_directory().join("later.json")) {
        Ok(ids) => { let mut later = s.later.borrow_mut(); later.ids = ids; later.error = None; },
        Err(error) => s.later.borrow_mut().error = Some(format!("Saved-for-later threads unavailable: {error}"))
    }
}
pub fn toggle(s: &mut State, id: &str) {
    if !crate::identity::valid_id(id) { return; }
    let saved = !contains(s, id);
    if s.demo { let mut later = s.later.borrow_mut(); if saved { later.ids.insert(id.into()); } else { later.ids.remove(id); } return; }
    match crate::pins::set(&crate::appearance::state_directory().join("later.json"), id, saved) {
        Ok(ids) => { let mut later = s.later.borrow_mut(); later.ids = ids; later.error = None; },
        Err(error) => s.later.borrow_mut().error = Some(format!("Could not save Later preference: {error}"))
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn later_is_independent_of_pins_and_read_receipts_and_shared_by_windows() {
        let mut state = crate::initial(); state.demo = true; let id = "1580548865910898688";
        let other_window = state.later.clone(); let seen = state.seen.clone();
        toggle(&mut state, id); assert!(other_window.borrow().ids.contains(id)); assert_eq!(state.seen, seen); assert!(state.pins.ids.is_empty());
        toggle(&mut state, id); assert!(!other_window.borrow().ids.contains(id));
        toggle(&mut state, "file:///unsafe"); assert!(other_window.borrow().ids.is_empty());
    }
}
