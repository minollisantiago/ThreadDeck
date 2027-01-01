use crate::{State, appearance::Theme, load_older, show_live};
#[path="conversation_loading.rs"] pub(crate) mod loading;
#[path="conversation_recovery.rs"] pub(crate) mod recovery;
use rune::{Curve, Cx, Easing, El, GrowthSpec, ScrollSpec, TextStyle, Tx, col, el, row, text, text_input};

fn font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.55) }
pub(crate) fn button(t: Theme, key: impl Into<String>, label: impl Into<String>, active: bool,
    action: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let label = label.into();
    el().key(key).role("button").label(label.clone()).focusable(true).min_h(36.0).px(12.0).center().radius(8.0)
        .fill(if active { t.row } else { t.surface }).hover(t.hover).focus_ring(2.0, 2.0, t.ink)
        .child(text(label).font(font(11.0)).color(if active { t.ink } else { t.muted })).on_press(action)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // Rune otherwise leaves press targets on the arrow. Explicit editor and
    // resize cursors take precedence, and disabled controls stay on the arrow.
    cx.press_cursor(rune::Cursor::Pointer);
    s.transcript_reduced_motion.set(cx.is_reduced_motion());
    crate::workspace_rail::configure_help(s, cx);
    let viewport=cx.window_size();let body = workspace(s, viewport, cx.is_reduced_motion());
    let custom_chrome = crate::window_chrome::enabled();
    let body=if custom_chrome { crate::window_chrome::frame(s, cx, body) } else { body };
    // The image lightbox covers/centers in the full window, including its custom
    // titlebar, like Electron's fixed dialog even when the window is maximized.
    let root = el().w_full().h_full().on_key_preview(crate::finder::shortcuts)
        .on_physical_input(crate::voice_call::shortcut)
        .on_layout_tx(crate::responsive::observe)
        .on_any_press(|s:&mut State,_,_,_|s.finder.space_prefix=None)
        .child(body).child(crate::session_controls::modal(s)).child(crate::project_browser::modal(s,viewport)).child(crate::rename::modal(s)).child(crate::project_create::modal(s,viewport))
        .child(crate::schedule_editor::modal(s,viewport)).child(crate::proposal_actions::modal(s,viewport)).child(crate::proposal_launch::modal(s,viewport))
        .child(crate::proposals::empty::modal(s,viewport))
        .child(crate::retention::settings_dialog(s, viewport))
        .child(crate::retention::removal::dialog(s, viewport))
        .child(crate::attachment_preview::permission(s))
        .child(crate::keyboard_reference::view(s, viewport))
        .child(crate::attachments::image_dialog(s,viewport).unwrap_or_else(el)).child(crate::pins::modal(s));
    if custom_chrome { crate::window_chrome::with_top_edge(root, cx, s.preferences.theme().rule) } else { root }
}
fn workspace(s: &State, window_size: (f32, f32), reduced_motion: bool) -> El {
    if let Some(startup) = crate::startup::view(s, reduced_motion) { return startup; }
    let t = s.preferences.theme();
    let subtitle = if s.replay_mode { "Synthetic workload · no model requests · Markdown + code" } else { &s.status };
    let utility_visible = s.preferences.diagnostics || s.replay_mode || s.navigation.open || s.older_error.is_some();
    let mut header = col().w_full().px(24.0).py(if utility_visible { 10.0 } else { 0.0 }).gap(10.0);
    if s.preferences.diagnostics || s.replay_mode { header = header.child(text(subtitle).role("status").font(font(10.0)).color(t.muted).w_full().wrap()); }
    if s.replay_mode && !s.demo {
        header = header.child(button(t, "live-mode", "Live reader", false, |s, _| show_live(s)));
    }
    if !s.replay_mode && !s.messages.is_empty() && (s.preferences.diagnostics || s.demo) {
        let mut tools = row().w_full().min_h(36.0).gap(8.0).center_y();
        if s.messages.len() > 50 {
            tools = tools.child(button(t, "oldest-loaded", "Oldest loaded", false, |s, tx| { tx.scroll_to_y(s.viewport_key(), 0.0); s.away = true; }));
        }
        if s.preferences.diagnostics { tools = tools.child(text(format!("{} loaded · virtualized", s.messages.len())).key("loaded-count").font(font(10.0)).color(t.muted).wrap()); }
        header = header.child(tools);
    }
    if !s.replay_mode && let Some(error) = &s.older_error { header = header.child(text(error.clone()).key("history-page-error").role("alert").font(font(11.0)).color(t.danger).w_full().wrap()); }
    if s.replay_mode {
        header = header.child(row().gap(6.0).w_full()
            .child(button(t, "replay-play", if s.replay.running { "Pause" } else { "Play" }, s.replay.running, |s, _| {
                if s.replay.messages[1].body.len() == crate::replay::SOURCE.len() { s.replay.restart(); s.replay.running = false; }
                s.replay.running = !s.replay.running; s.replay.last_tick = None;
            }))
            .child(button(t, "replay-restart", "Restart", false, |s, _| { s.replay.restart(); s.away = false; }))
            .child(button(t, "rate-slow", "40 char/s", s.replay.rate == 40, |s, _| { s.replay.rate = 40; s.replay.credit = 0.0; s.replay.last_tick = None; }))
            .child(button(t, "rate-fast", "160 char/s", s.replay.rate == 160, |s, _| { s.replay.rate = 160; s.replay.credit = 0.0; s.replay.last_tick = None; }))
            .child(button(t, "rate-burst", "Burst", s.replay.rate == 8192, |s, _| { s.replay.rate = 8192; s.replay.credit = 0.0; s.replay.last_tick = None; })));
    }
    if !s.replay_mode && s.thread.is_some() && s.navigation.open {
        header = header.child(row().w_full().gap(8.0)
            .child(text_input(&s.navigation.query, font(11.0)).key("message-find").label("Find words in published messages")
                .placeholder("Find in conversation…", t.muted).color(t.text).grow(1.0).min_w(0.0).h(36.0).padding(8.0).fill(t.ground).radius(8.0)
                .focus_ring(2.0, 2.0, t.ink).single_line().on_edit(|s: &mut State| &mut s.navigation.query)
                .on_input_key(|s: &mut State, event: &rune::KeyEvent, tx| {
                    if event.key == rune::Key::Enter && event.mods.shift { crate::navigation::step(s, true, tx); return true; } false
                })
                .on_submit(|s: &mut State, tx: &mut Tx| crate::navigation::step(s, false, tx)))
            .child(button(t, "find-message", "Find", false, |s, _| { let query = s.navigation.query.text.clone(); s.navigation.start(&query); }))
            .child(button(t, "find-previous", "Previous", false, |s, tx| crate::navigation::step(s, true, tx)).help("Previous matching message · Shift+Enter").disabled(s.navigation.active || s.navigation.query.text.trim().is_empty()))
            .child(button(t, "find-next", "Next", false, |s, tx| crate::navigation::step(s, false, tx)).help("Next matching message · Enter").disabled(s.navigation.active || s.navigation.query.text.trim().is_empty()))
            .child(button(t, "cancel-find", "Clear", false, |s, _| s.navigation = Default::default())));
        if !s.navigation.status.is_empty() { header = header.child(text(s.navigation.status.clone()).key("find-status").role("status").font(font(10.0)).color(t.muted).w_full().wrap()); }
    }
    let failure = recovery::error(s);
    if failure.is_none() && !s.replay_mode && s.thread.is_some() && (s.history_error.is_some() || (s.transcript_stale && !s.cursor.is_empty())) {
        header = header.child(row().key("history-stale-banner").w_full().gap(12.0).center_y().py(10.0)
            .child(text(s.history_error.as_deref().unwrap_or("Published history may be out of date.")).role("alert").font(font(11.0)).color(t.danger).grow(1.0).min_w(0.0).wrap())
            .child(button(t, "reconnect-history", "Reconnect", false, |s, _| { s.next_poll = 0.0; crate::request_history(s); crate::refresh(s); })));
        header = header.child(crate::rich_content::discord_action(s, "history-error-discord", "View history in Discord"));
    }
    let messages = s.shown_messages();
    let small=crate::responsive::small(s);
    let loading=loading::visible(s) && failure.is_none();
    let mut document = col().key("message-rows").w_full().max_w(848.0);
    document=if failure.is_some() {document.padding(24.0).grow(1.0)}
        else if loading {document.padding(24.0).items_center()} else {document.px(if small{20.0}else{24.0}).py(if small{26.0}else{32.0})};
    if !messages.is_empty() {
        // The unread divider is a marker, not a selection. Only explicit
        // navigation may reveal a row while the reader is above the tail.
        document = document.growth(GrowthSpec::default()).reveal_selected(true).virtual_selected_row(s.navigation.target.as_deref())
            .virtual_rows(messages.len(), 220.0, |s: &State, i| s.shown_messages()[i].id.as_str().into(), message_row);
    } else if let Some(detail) = failure {
        document = document.child(recovery::view(s, detail));
    } else {
        if crate::conversation_empty::visible(s){document=document.grow(1.0).min_h(384.0).justify_center();}
        document = document.child(conversation_state(s,reduced_motion));
    }
    // A tall placeholder starts at the top. Its scroll position must never
    // become a reading anchor or make the first real page appear scrolled up.
    // Rune paints the pane border inside the layout box. Match the composer's
    // inset so transcript columns use the same content width as Chromium.
    let viewport = col().w_full().grow(1.0).min_h(0.0).px(if s.detached {0.0} else {1.0}).items_center();
    let viewport = if failure.is_some() {viewport.key(format!("recovery-scroll-{}",s.generation)).scroll(ScrollSpec::default())}
        else if loading {viewport.key(format!("loading-scroll-{}",s.generation)).scroll(ScrollSpec::default())}
        else {viewport.key(s.viewport_key()).scroll(ScrollSpec::stick_bottom())
        // Rune compares gap > margin; Electron follows while gap < 80.
        .on_scroll_tail_gap_if(80.0_f32.next_down(), |s: &mut State, away| {
            if away && !s.away { crate::unread::leaving_tail(s); }
            let changed = s.away != away; s.away = away;
            if !away { s.changed_while_away = false; } changed
        })};
    // Keep the paging control in the scroll flow, outside the virtual rows
    // so reading anchors and search targets are always published IDs.
    let viewport = if !s.demo && !s.replay_mode && s.before.is_some() && !messages.is_empty() {
        let label = if s.loading_older { "Loading earlier…" } else { "Load earlier messages" };
        viewport.child(crate::dialogs::press(el().key("load-earlier").role("button").label(label).focusable(true)
            .min_h(24.0).mt(if small {26.0} else {32.0}).mb(24.0).center().focus_ring(2.0,3.0,t.accent)
            .child(text(label).font(font(12.0)).color(t.ink)), |s, _| load_older(s)).disabled(s.loading_older))
            .child(document.pt(0.0))
    } else { viewport.child(document) };
    let viewport=viewport.child(crate::compose_ui::outgoing(s));
    let mut transcript = col().key("transcript-host").w_full().grow(1.0).min_h(0.0).child(viewport);
    if s.away {
        transcript = transcript.child(crate::composer_chrome::latest(s));
    }
    let mut footer = col().w_full().px(24.0).py(12.0).gap(8.0).border_sides([1.0, 0.0, 0.0, 0.0], t.rule);
    if s.preferences.diagnostics {
        let metrics = if s.replay_mode { format!("{} chars/s · {} chars · {} updates · {:.1}s active", s.replay.rate, s.replay.delivered, s.replay.updates, s.replay.elapsed) }
            else { format!("Kimaki bridge · {} live upserts/deletes · 500 ms polling", s.live_changes) };
        footer = footer.child(text(s.renderer.clone()).key("renderer-info").font(font(10.0)).color(t.muted).w_full().wrap())
            .child(text(metrics).key("workload-metrics").font(font(10.0)).color(t.muted).w_full().wrap());
    }
    let chrome_motion: rune::Anim = if s.shell.sidebar_resizing { rune::Anim::INSTANT } else { Curve::tween(0.26, Easing::cubic(0.22, 1.0, 0.36, 1.0)).into() };
    let expanded = s.composer.expanded && !s.replay_mode;
    let composer = col().w_full().px(1.0).pb(1.0).items_center().child(crate::compose_ui::view(s));
    let conversation = col().key("conversation-pane").frame_motion(chrome_motion).grow(1.0).min_w(0.0).h_full().radius(14.0).clip_rounded(14.0).fill(t.surface).border(1.0, t.rule)
        .child(crate::chat_header::view(s)).child(if expanded { el() } else { header }).child(if expanded { el() } else { transcript })
        .child(if expanded { composer.grow(1.0).min_h(0.0) } else { composer })
        .child(if s.preferences.diagnostics { footer } else { el() });
    // Keep the browser mounted so closing clips/slides its existing
    // surface instead of removing it. The slot includes its trailing gutter.
    let narrow=!s.detached&&window_size.0<crate::responsive::DRAWER_BELOW;
    let mobile=!s.detached&&window_size.0<=crate::responsive::MOBILE_MAX;
    let hidden = s.preferences.sidebar_hidden||narrow;
    let sidebar_width = crate::sidebar_resize::width(s.preferences.sidebar_width, window_size.0);
    let browser_content=if s.plugins.visible && s.plugins.calendar_view.visible { crate::calendar::sidebar(s) } else if s.proposals.visible { crate::proposals::sidebar(s) } else if s.schedules.visible { crate::schedules::sidebar(s) } else { crate::shell::browser(s) };
    let browser_content = crate::voice_call::sidebar(s,browser_content);
    let mut browser = (if narrow{el()}else{browser_content.clone()}).w(sidebar_width).absolute(0.0, 0.0).offset(if hidden { -sidebar_width } else { 0.0 }, 0.0)
        .offset_motion(chrome_motion);
    if hidden { browser = browser.inert().a11y_hidden(); }
    // Animate only visibility; direct resizing must follow the pointer without lag.
    let sidebar = el().key("sidebar-slot").w(if hidden { 0.0 } else { sidebar_width + 12.0 }).h_full().clip_x().frame_motion(chrome_motion).child(browser)
        .child(if hidden { el() } else { crate::sidebar_resize::handle(s, window_size.0).absolute(sidebar_width, 0.0) });
    let mut workspace = row().w_full().h_full().padding(12.0).fill(t.ground);
    if mobile {
        workspace = col().w_full().h_full().padding(7.0).gap(7.0).fill(t.ground).child(crate::workspace_rail::header(s));
    } else if !s.detached { workspace = workspace.child(crate::shell::rail(s, window_size)).child(el().w(12.0)).child(sidebar); }
    let pane = if s.plugins.visible { crate::plugins::view_with_motion(s, reduced_motion) } else if s.proposals.visible { crate::proposals::view(s) } else if s.schedules.visible { crate::schedules::view(s) } else if s.retention.open { crate::retention::view(s) } else if s.catch_up.tab_open {
        col().key("review-workspace").grow(1.0).min_w(0.0).h_full().fill(t.surface).radius(14.0).clip_rounded(14.0).border(1.0, t.rule)
            .child(crate::catch_up::tabs(s,(window_size.0-if mobile{14.0}else if s.detached{24.0}else{100.0+if hidden{0.0}else{sidebar_width+12.0}}).max(0.0))).child(if s.catch_up.visible { crate::catch_up::view(s,window_size.0) } else { conversation.border(0.0, t.rule).radius(0.0).clip_rounded(0.0) })
    } else { conversation };
    // Keep the covered document mounted: opening/cancelling search must not
    // recreate its composer, lose its reading position or expose hidden controls.
    let overlay = if crate::attachments::is_document_preview(s) {
        Some(col().key("attachment-preview-document").w_full().h_full().radius(14.0).clip_rounded(14.0).fill(t.surface).border(1.0,t.rule)
            .child(crate::chat_header::view(s)).child(crate::attachment_preview::view(s)))
    } else if s.finder.active {
        Some(crate::search_workspace::view(s))
    } else {
        s.moonlight.as_ref().map(|scene| scene.view(s, reduced_motion))
    };
    let pane = col().key("document-host").frame_motion(chrome_motion).grow(1.0).min_w(0.0).h_full()
        .child(if overlay.is_some() { pane.w_full().inert().a11y_hidden().opacity(0.0).opacity_motion(rune::Anim::INSTANT) } else { pane.w_full() })
        .child(overlay.map_or_else(el, |view| view.absolute(0.0, 0.0)));
    let content = if mobile {
        let active = if crate::responsive::has_document(s) { pane } else { browser_content.clone() };
        el().w_full().grow(1.0).min_h(0.0).child(active.w_full().h_full())
    } else { pane };
    el().w_full().h_full().child(workspace.child(content)).child(crate::responsive::drawer(s,window_size,browser_content)).child(crate::workspace_rail::overlay(s)).child(crate::shell::popup(s,window_size)).child(preview_view(s,window_size)).child(if s.commands.inline{el()}else{crate::command_picker::modal(s)}).child(crate::model_picker::modal(s)).child(crate::calendar::overlays(s))
}

fn conversation_state(s: &State,reduced:bool) -> El {
    if crate::conversation_empty::visible(s) { return crate::conversation_empty::view(s,reduced); }
    if s.project_draft.is_some() { return el(); }
    let t = s.preferences.theme();
    if loading::visible(s) {return loading::view(s,reduced);}
    let (title, detail) = if s.thread.is_none() { ("Loading thread…", "Waiting for the session inventory.") }
        else { ("No published messages yet", "Send a prompt below to start this conversation.") };
    col().key("conversation-empty").w_full().min_h(220.0).center().gap(12.0)
        .child(crate::shell::icon(s, "MessagesSquare", 28.0, t.subtle))
        .child(text(title).font(TextStyle::new(16.0, 500.0)).color(t.text))
        .child(text(detail).font(font(12.0)).color(t.subtle).w_full().wrap())
}

fn message_row(s: &State, index: usize) -> El {
    let t = s.preferences.theme(); let messages = s.shown_messages(); let message = &messages[index];
    let start = crate::transcript::group_start(messages, index);
    let end = crate::transcript::group_end(messages, index);
    let assistant = crate::transcript::role(message) == crate::transcript::Role::Assistant;
    let working = assistant && end + 1 == messages.len() && if s.replay_mode { s.replay.running } else { crate::chat_header::working(s) };
    let expression = crate::transcript::expression(assistant && end + 1 == messages.len(),
        !s.replay_mode && s.transcript_stale, working, end > start || message.edited_at.is_some());
    let matched = !s.replay_mode && s.navigation.target.as_deref() == Some(&message.id);
    let mut content = col().grow(1.0).min_w(0.0).gap(0.0).focus_selected(matched);
    if !s.replay_mode && s.unread.target.as_deref() == Some(&message.id) {
        content = content.child(row().key("unread-divider").role("separator").label("Unread responses start here").w_full().gap(10.0).center_y().pb(12.0)
            .child(el().grow(1.0).h(1.0).fill(t.accent)).child(text("Unread responses").font(font(10.0)).color(t.ink)));
    }
    if index == start { content = content.child(crate::transcript::metadata(s, message, working)); }
    let body = crate::transcript::body(message);
    if !message.rich.nodes.is_empty() || !message.attachments.is_empty() {
        content = content.child(crate::rich_content::view(s, message, index));
    } else if body.is_empty() {
        if s.replay_mode { content = content.child(text(if s.replay.running { "Receiving text…" } else { "Press Play to stream the workload." }).font(font(13.0)).color(t.muted)); }
        else if message.attachments.is_empty() { content = content.child(text("No text content · view rich content in Discord").font(font(12.0)).color(t.subtle).w_full().wrap()); }
    } else {
        content = content.child(crate::rich_text::view(s, message, index));
    }
    if let Some(edited) = &message.edited_at {
        content = content.child(text("edited").key(format!("message-edited-{}", message.id)).help(crate::transcript::timestamp(edited).1).font(font(10.0)).color(t.subtle).my(6.0));
    }
    if index == end && assistant && !working {
        content = content.child(crate::rich_text::response_copy(s, &messages[start..=index]));
    }
    if matched { content = content.radius(8.0).fill(t.row).border(2.0, t.ink); }
    let small=crate::responsive::small(s);
    row().w_full().gap(if small{12.0}else{16.0}).pb(if index == end { 36.0 } else { 8.0 })
        .child(if index == start { crate::transcript::avatar(s, message, expression) } else { el().w(if small{26.0}else{32.0}).a11y_hidden() })
        .child(content)
}

fn preview_view(s: &State, _viewport:(f32,f32)) -> El {
    if crate::attachments::is_image_preview(s)||crate::attachments::is_document_preview(s){return el();}
    if !s.preview.open { return el(); } let t = s.preferences.theme();
    let mut preview = col().key("attachment-preview").w_full().max_w(840.0).max_h(650.0).padding(18.0).gap(12.0).radius(12.0).fill(t.surface).border(1.0, t.rule)
        .child(row().w_full().gap(8.0).child(text(s.preview.title.clone()).font(font(12.0)).color(t.text).grow(1.0).min_w(0.0).wrap())
            .child(button(t, "close-preview", "Close preview", false, |s, _| { s.preview.close(); })))
        .child(text(s.preview.status.clone()).role("status").font(font(10.0)).color(t.muted).w_full().wrap());
    if s.preview.audio.is_some() {
        preview = preview.child(button(t, "play-audio-preview", "Open audio player", false, crate::attachments::play_audio).disabled(s.preview.player.is_some()))
            .child(text("Play, pause, seek, speed and volume in a separate local-only player. No microphone permission. Unsupported formats retain the Download fallback.").font(font(10.0)).color(t.muted).w_full().wrap());
    }
    el().key("attachment-preview-dialog").role("dialog").label(format!("Preview {}", s.preview.title)).absolute(0.0, 0.0).w_full().h_full().padding(32.0).center()
        .fill(crate::appearance::hex("#000000").alpha(0.7)).focus_return(s.preview.opener.clone())
        .modal_tx(true, |s: &mut State, _: &mut Tx| s.preview.close()).child(preview)
}

#[cfg(test)] mod conversation_state_tests {
    use super::*;
    use rune::{Env, Runtime};
    #[test] fn loading_uses_skeletons_and_never_claims_the_thread_is_empty() {
        let mut s = crate::initial(); s.messages.clear(); s.thread = Some("1580548865910898688".into()); s.cursor.clear(); s.busy = true;
        let mut rt = Runtime::new(s, |s, _| conversation_state(s,false), (800.0, 500.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("conversation-loading").is_some()); assert!(rt.find("conversation-empty").is_none());
    }
}

#[cfg(test)]
mod sidebar_motion_tests {
    use super::*;
    use rune::{Env, Runtime};

    fn runtime(hidden: bool, reduced: bool) -> Runtime<State> {
        let mut state = crate::initial();
        state.demo = true;
        state.replay_mode = false;
        state.preferences = crate::appearance::Preferences { sidebar_hidden: hidden, ..Default::default() };
        let mut rt = Runtime::new(state, view, (1440.0, 940.0), Env::new(true, 1.0));
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.0);
        rt
    }
    fn toggle(rt: &mut Runtime<State>) {
        let (x, y) = rt.find("sidebar-toggle").unwrap();
        rt.pointer_down(x, y); rt.pointer_up(x, y);
    }
    fn width(rt: &Runtime<State>) -> f32 { rt.presented("sidebar-slot").unwrap().0[2] }
    fn advance(rt: &mut Runtime<State>, frames: usize) { for _ in 0..frames { rt.frame(1.0 / 60.0); } }

    #[test]
    fn workspace_pointer_and_hover_help() {
        let mut rt = runtime(false, true);
        for (key, label) in [("rail-schedules", "Schedules"), ("sidebar-search", "Search threads · Ctrl+K"),
            ("thread-options", "Thread options"), ("profile-trigger", "Profile and preferences")] {
            let (x,y) = rt.find(key).unwrap();
            rt.pointer_move(x,y);
            advance(&mut rt, 30);
            assert_eq!(rt.cursor(), rune::Cursor::Pointer, "{key}");
            assert_eq!(rt.help_tooltip().map(|(label,_)|label), Some(label), "{key}");
        }
        let (x,y) = rt.find("sidebar-resizer").unwrap();
        rt.pointer_move(x,y);
        advance(&mut rt, 30);
        assert_ne!(rt.cursor(), rune::Cursor::Pointer);
        assert!(rt.help_tooltip().is_none());
    }

    #[test]
    fn dragging_resizes_the_shared_sidebar_without_animation_lag() {
        let mut state = crate::initial(); state.demo = true; state.replay_mode = false;
        state.preferences = Default::default();
        let mut rt = Runtime::new(state, view, (1920.0, 940.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let (x,y) = rt.find("sidebar-resizer").unwrap();
        rt.pointer_down(x,y); rt.pointer_move(x+60.0,y); rt.frame(1.0/60.0);
        assert!((width(&rt)-502.0).abs()<0.1, "{:?}", rt.presented("sidebar-slot"));
        assert!((rt.presented("thread-sidebar").unwrap().0[2]-490.0).abs()<0.1);
        rt.pointer_up(x+60.0,y); advance(&mut rt,30);
        assert!((width(&rt)-502.0).abs()<0.1);
        toggle(&mut rt); advance(&mut rt,30); toggle(&mut rt); advance(&mut rt,30);
        assert!((width(&rt)-502.0).abs()<0.1);
    }

    #[test]
    fn closes_and_opens_without_changing_rail_geometry() {
        let mut rt = runtime(false, false);
        assert_eq!(width(&rt), 442.0);
        toggle(&mut rt); advance(&mut rt, 5);
        let middle = width(&rt);
        assert!(middle > 0.0 && middle < 442.0, "closing width: {middle}");
        assert_eq!(rt.presented("workspace-rail").unwrap().0, [12.0, 12.0, 64.0, 916.0]);
        advance(&mut rt, 25);
        assert!(width(&rt).abs() < 0.1);
        assert!((rt.presented("conversation-pane").unwrap().0[0] - 88.0).abs() < 0.1, "{:?}", rt.presented("conversation-pane"));
        toggle(&mut rt); advance(&mut rt, 5);
        assert!(width(&rt) > 0.0 && width(&rt) < 442.0);
        advance(&mut rt, 25);
        assert!((width(&rt) - 442.0).abs() < 0.1);
        assert!((rt.presented("conversation-pane").unwrap().0[0] - 530.0).abs() < 0.1);
    }
    #[test]
    fn reversing_a_close_continues_from_its_presented_width() {
        let mut rt = runtime(false, false);
        toggle(&mut rt); advance(&mut rt, 5);
        let before = width(&rt);
        toggle(&mut rt); rt.frame(0.0);
        assert!((width(&rt) - before).abs() < 0.1, "must not jump to either endpoint");
        advance(&mut rt, 5);
        assert!(width(&rt) > before);
        advance(&mut rt, 25);
        assert!((width(&rt) - 442.0).abs() < 0.1);
    }
    #[test]
    fn reduced_motion_snaps_and_a_hidden_start_has_no_entrance() {
        let mut rt = runtime(true, true);
        assert!(width(&rt).abs() < 0.1);
        toggle(&mut rt); rt.frame(0.0);
        assert!((width(&rt) - 442.0).abs() < 0.1);
        toggle(&mut rt); rt.frame(0.0);
        assert!(width(&rt).abs() < 0.1);
    }
    #[test]
    fn opening_main_body_search_does_not_expand_the_sidebar() {
        let mut rt = runtime(true, false);
        rt.on_key = Some(crate::shell::input_key);
        rt.key(rune::KeyEvent {key:rune::Key::Command('k'),mods:rune::Mods {cmd:true,..Default::default()}});rt.frame(0.0);
        assert!(width(&rt).abs() < 0.1);
        assert!(rt.state.finder.active);
        assert!(rt.find("search-workspace").is_some());
    }
}
