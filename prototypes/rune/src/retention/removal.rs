//! A single visible thread uses the same preview token and verified export as Manage.
use super::{State, Session, Tx, Value, dialogs, el, json, row, text, El};

enum Phase {
    Waiting,
    Checking,
    Ready { token: String, count: u64 },
    Deleting,
    Failed(String),
}

pub struct Review {
    id: String,
    thread: String,
    project: String,
    title: String,
    phase: Phase,
    pub from_sidebar: bool,
}

pub fn open(s: &mut State, session: &Session, tx: &mut Tx) {
    if s.retention.removal.is_some() || !crate::rename::available_for(s, session) { return; }
    let Some(thread) = &session.thread_id else { return };
    let Some(project) = s.projects.iter().find(|p| p.sessions.iter().any(|x| x.id == session.id && x.thread_id == session.thread_id)) else { return };
    s.retention.removal = Some(Review {
        id: session.id.clone(), thread: thread.clone(), project: project.id.clone(),
        title: session.title.clone(), phase: Phase::Waiting, from_sidebar: false,
    });
    tx.focus("delete-thread-cancel", true);
    tx.request_poll();
}

// Serialize with the regular heartbeat, refreshing the window lease and local
// protections immediately before each operation. Detached windows only lease.
fn submit(s: &mut State, job: Value, phase: Phase) {
    let sync = super::sync(s);
    let Some(review) = &mut s.retention.removal else { return };
    if s.demo || s.replay_mode || !s.chat_header.connected() || s.pins.error.is_some()
        || s.later.borrow().error.is_some() || s.manual_unread.borrow().error.is_some() {
        review.phase = Phase::Failed("Cannot verify thread protections. Refresh and try again.".into());
        return;
    }
    if sync["protected"].as_array().is_some_and(|ids| ids.iter().any(|id| id == &review.id)) {
        review.phase = Phase::Failed("Check pins, Later, unread messages, drafts and pending work before deleting this thread.".into());
        return;
    }
    review.phase = phase;
    let thread = review.thread.clone();
    super::dispatch(s, vec![sync, job], Some(thread));
}

pub(super) fn start_preview(s: &mut State) -> bool {
    let Some(review) = &s.retention.removal else { return false };
    if !matches!(review.phase, Phase::Waiting) { return false; }
    let job = json!({"action":"previewThread", "id":review.id, "projectId":review.project,
        "threadId":review.thread, "window":s.desktop_id});
    submit(s, job, Phase::Checking);
    true
}

fn confirm(s: &mut State, _: &mut Tx) {
    if s.retention.busy { return; }
    let Some(Review { phase: Phase::Ready { token, .. }, .. }) = &s.retention.removal else { return };
    let job = json!({"action":"delete", "token":token, "confirmation":"DELETE"});
    submit(s, job, Phase::Deleting);
}

fn cancel(s: &mut State, _: &mut Tx) {
    if !matches!(s.retention.removal.as_ref().map(|r| &r.phase), Some(Phase::Deleting)) {
        s.retention.removal = None;
    }
}

pub(super) fn finish(s: &mut State, result: Result<Value, String>, tx: &mut Tx) {
    let Some(review) = &mut s.retention.removal else { return };
    // A canceled preview may complete while a different review waits to start.
    if !matches!(review.phase, Phase::Checking | Phase::Deleting) { return; }
    let results = match result {
        Ok(values) => values,
        Err(error) => { review.phase = Phase::Failed(error); return; }
    };
    let value = &results[1];
    if matches!(review.phase, Phase::Checking) {
        review.phase = match (value["token"].as_str(), value["count"].as_u64(), value["title"].as_str()) {
            (Some(token), Some(count), Some(title)) if count > 0 && !token.is_empty() => {
                review.title = title.to_owned();
                Phase::Ready { token: token.to_owned(), count }
            }
            _ => Phase::Failed("Could not verify the deletion preview.".into()),
        };
        return;
    }
    if !value["count"].as_u64().is_some_and(|count| count > 0) {
        review.phase = Phase::Failed("Deletion could not be confirmed. Check Exports & recovery.".into());
        return;
    }
    let review = s.retention.removal.take().unwrap();
    crate::route_history::removed(s, &review.id, &review.thread, tx);
    s.retention.next = 0.;
    crate::refresh(s);
}

pub fn dialog(s: &State, viewport: (f32, f32)) -> El {
    let Some(review) = &s.retention.removal else { return el() };
    let t = s.preferences.theme();
    let trigger = if review.from_sidebar {
        s.projects.iter().flat_map(|p| &p.sessions).position(|x| x.id == review.id)
            .map(|i| format!("thread-{i}")).unwrap_or_default()
    } else { "delete-thread".into() };
    let deleting = matches!(review.phase, Phase::Deleting);
    let failed = matches!(review.phase, Phase::Failed(_));
    let message = match &review.phase {
        Phase::Waiting | Phase::Checking => "Checking this thread…".into(),
        Phase::Failed(error) => error.clone(),
        Phase::Deleting => "Saving the transcript and deleting the thread…".into(),
        Phase::Ready { count, .. } => {
            let children = match count - 1 {
                0 => String::new(), 1 => " and 1 child session".into(), n => format!(" and {n} child sessions"),
            };
            format!("This removes the thread from ThreadDeck and permanently deletes its OpenCode session{children}. Discord messages stay, but you may lose the ability to resume the thread. A private transcript is saved first, but it can’t restore the full session.")
        }
    };
    let mut actions = row().w_full().justify_end().gap(8.).flex_wrap()
        .child(dialogs::action(s, "delete-thread-cancel", if failed { "Close" } else { "Cancel" }, false, false, cancel).disabled(deleting));
    if !failed {
        actions = actions.child(dialogs::action(s, "delete-thread-confirm", "Delete thread", true, true, confirm)
            .disabled(s.retention.busy || !matches!(review.phase, Phase::Ready { .. })));
    }
    let body = rune::col().w_full().padding(24.).gap(12.)
        .child(text("Delete thread?").font(dialogs::font(16.)).color(t.text))
        .child(text(&review.title).font(dialogs::font(13.)).color(t.text).w_full().wrap())
        .child(text(message).role(if failed { "alert" } else { "status" }).font(dialogs::font(13.))
            .color(if failed { t.danger } else { t.muted }).w_full().wrap())
        .child(actions);
    dialogs::overlay("delete-thread-dialog", "Delete thread?", trigger, cancel)
        .child(dialogs::frame(s, "delete-thread-frame", 420.).child(dialogs::scroll_body(body, viewport.1 - 36.)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(phase: Phase) -> Review {
        Review { id: "ses_test".into(), thread: "1580548865910898688".into(), project: "project".into(),
            title: "Unwanted thread".into(), phase, from_sidebar: false }
    }

    #[test]
    fn escape_cancels_and_late_preview_cannot_authorize_another_thread() {
        let mut s = crate::initial();
        s.retention.removal = Some(fixture(Phase::Checking));
        let mut rt = rune::Runtime::new(s, |s, _| dialog(s, (420., 600.)), (420., 600.), rune::Env::new(true, 1.));
        rt.frame(0.);
        rt.update(|_, tx| tx.focus("delete-thread-cancel", true));
        rt.frame(0.);
        rt.key(rune::Key::Escape.into());
        rt.frame(0.);
        assert!(rt.state.retention.removal.is_none());
        rt.update(|s, tx| {
            s.retention.removal = Some(Review { id: "other".into(), ..fixture(Phase::Waiting) });
            finish(s, Ok(json!([{}, {"token":"old", "count":2, "title":"old"}])), tx);
            assert!(matches!(s.retention.removal.as_ref().unwrap().phase, Phase::Waiting));
        });
    }

    #[test]
    fn only_confirmed_removal_clears_the_matching_open_thread_and_history() {
        let mut s = crate::initial();
        s.demo = true;
        s.replay_mode = false;
        let review = fixture(Phase::Deleting);
        s.thread = Some(review.thread.clone());
        crate::route_history::checkpoint(&mut s);
        s.retention.removal = Some(review);
        let mut rt = rune::Runtime::new(s, |_, _| el(), (420., 600.), rune::Env::new(true, 1.));
        rt.update(|s, tx| {
            cancel(s, tx);
            assert!(s.retention.removal.is_some());
            finish(s, Err("Uncertain".into()), tx);
            assert!(s.thread.is_some() && s.routes.can_back());
            s.retention.removal = Some(Review { thread: "other".into(), ..fixture(Phase::Deleting) });
            finish(s, Ok(json!([{}, {"count":1}])), tx);
            assert!(s.thread.is_some());
            s.retention.removal = Some(fixture(Phase::Deleting));
            finish(s, Ok(json!([{}, {"count":1}])), tx);
            assert!(s.thread.is_none() && !s.routes.can_back());
        });
    }
}
