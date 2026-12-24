//! Initial connection failures occupy the transcript. Keep already loaded
//! messages readable under the existing stale-history banner during outages.
use crate::{State, chat_header, dialogs, rich_content};
use rune::{Align, El, ElementShader, Image, ImageFilter, TextStyle, Tx, col, el, row, text};
use std::cell::OnceCell;

#[derive(Default)]
pub(crate) struct Artwork {
    signal: [OnceCell<Image>; 2],
    thread: [OnceCell<Image>; 2],
    fishing: [OnceCell<Image>; 2],
    sleep: [OnceCell<Image>; 2],
    watch: [OnceCell<Image>; 2],
}

#[derive(Clone, Copy)]
pub(crate) enum Scene { LostSignal, LostThread, Fishing, Sleep, Watch }

pub(crate) fn illustration(s: &State, scene: Scene, width: f32) -> El {
    sprite(s, scene, width, false).key("recovery-hush")
}

/// Shared Evenstar Ember frames. Keep the 160x96 grid sharp and load only the
/// selected scene and playback mode, including a real still for reduced motion.
pub(crate) fn sprite(s: &State, scene: Scene, width: f32, paused: bool) -> El {
    let art = &s.conversation_empty.artwork;
    let still = paused || s.transcript_reduced_motion.get();
    macro_rules! frames {
        ($path:literal) => {
            if still { include_bytes!(concat!("../../../", $path, ".png")) as &[u8] }
            else { include_bytes!(concat!("../../../", $path, ".apng")) as &[u8] }
        };
    }
    let (images, bytes): (_, &[u8]) = match scene {
        Scene::LostSignal => (&art.signal, frames!("public/assets/hush/lost-signal")),
        Scene::LostThread => (&art.thread, frames!("public/assets/hush/lost-thread")),
        Scene::Fishing => (&art.fishing, frames!("electron/hush/fishing")),
        Scene::Sleep => (&art.sleep, frames!("electron/hush/sleep")),
        Scene::Watch => (&art.watch, frames!("electron/hush/watch")),
    };
    let frame = el().w_full().max_w(width).aspect_ratio(160.0 / 96.0).a11y_hidden();
    let Some(cache) = &s.shell.cache else { return frame };
    let image = images[usize::from(still)].get_or_init(|| cache.load(bytes));
    frame.pixels(image.pixels()).image_filter(ImageFilter::Nearest)
}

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
    let mark = illustration(s, Scene::LostSignal, 320.0).mb(12.0);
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
