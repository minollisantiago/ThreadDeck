//! Initial connection failures occupy the transcript. Keep already loaded
//! messages readable under the existing stale-history banner during outages.
use crate::{State, chat_header, dialogs, rich_content};
use rune::{Align, El, ElementShader, Icon, TextStyle, Tx, col, el, row, text};

pub(crate) fn error(s: &State) -> Option<&str> {
    if s.replay_mode || s.thread.is_none() || !s.messages.is_empty() { return None; }
    s.controls.error.as_deref().or(s.history_error.as_deref())
}

fn reconnect(s: &mut State, tx: &mut Tx) {
    if error(s).is_none() { return; }
    // Reuse any automatic history request already in flight. Only explicit
    // retries transition back to the skeleton, so polling never flashes it.
    s.history_error = None;
    crate::request_history(s);
    crate::refresh(s);
    crate::session_controls::refresh(s);
    if let Some(thread) = &s.thread { tx.focus(format!("composer-{thread}"), true); }
}

pub(super) fn view(s: &State, detail: &str) -> El {
    let t = s.preferences.theme();
    let grid = ElementShader::new(include_str!("loading/recovery-grid.wgsl")).clock(false).uniform_color(t.rule);
    let mark = el().size(80.0, 80.0).center().mb(24.0).a11y_hidden()
        .child(el().absolute(39.5, -15.0).size(1.0, 110.0).fill(t.rule))
        .child(el().absolute(-15.0, 39.5).size(110.0, 1.0).fill(t.rule))
        .child(el().size(38.0, 38.0).fill(t.ground).child(rune::icon(&Icon {
            name: "conversation-unplug", view: 24.0, body: include_str!("../assets/Unplug.svg"),
        }, 38.0).color(t.accent)));
    let action = |key: &str, label: &str| el().key(key).label(label).focusable(true)
        .focus_ring(2.0, 3.0, t.accent).py(7.0).center()
        .child(text(label).font(TextStyle::new(11.0, 400.0).lh(17.05)).color(t.ink));
    let mut actions = row().w_full().flex_wrap().justify_center().center_y().gap(18.0).mt(22.0)
        .child(dialogs::press(action("reconnect-history", "Reconnect").role("button"), reconnect));
    if let Some(url) = chat_header::discord_url(s) {
        actions = actions.child(dialogs::press(action("history-error-discord", "Continue in Discord ↗").role("link"),
            move |s, tx| rich_content::external(s, &url, tx)));
    }
    let copy = col().role("alert").w_full().items_center().gap(10.0)
        .child(text("CONNECTION UNAVAILABLE").font(TextStyle::new(9.0, 400.0).lh(16.2).tracking(1.6)).color(t.subtle))
        .child(text("Can’t connect to this conversation").font(TextStyle::new(20.0, 500.0).lh(28.0).tracking(-0.6))
            .color(t.text).w_full().align(Align::Center).wrap())
        .child(text(detail).font(TextStyle::new(12.0, 400.0).lh(21.6)).color(t.muted).w_full().align(Align::Center).wrap_anywhere());
    col().key("conversation-recovery").w_full().grow(1.0).min_h(240.0).center().px(20.0).py(36.0)
        .child(el().absolute(0.0, 0.0).w_full().h_full().inert().a11y_hidden().shader(grid))
        .child(col().w_full().max_w(380.0).items_center().child(mark).child(copy).child(actions))
}
