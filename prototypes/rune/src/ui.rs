use crate::{State, appearance::Theme, load_older, show_live};
use rune::{Curve, Cx, Easing, El, GrowthSpec, ScrollSpec, TextStyle, Tx, col, el, row, text, text_input};
use rune_kit::{Markdown, MarkdownStyle, markdown::StreamSourceKey};

fn font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.55) }
fn button(t: Theme, key: impl Into<String>, label: impl Into<String>, active: bool,
    action: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let label = label.into();
    el().key(key).role("button").label(label.clone()).focusable(true).min_h(36.0).px(12.0).center().radius(8.0)
        .fill(if active { t.row } else { t.surface }).hover(t.hover).focus_ring(2.0, 2.0, t.ink)
        .child(text(label).font(font(11.0)).color(if active { t.ink } else { t.muted })).on_press(action)
}

pub fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = s.preferences.theme();
    let subtitle = if s.replay_mode { "Synthetic workload · no model requests · Markdown + code" } else { &s.status };
    let mut header = col().w_full().px(24.0).py(10.0).gap(10.0)
        .child(text(subtitle).role("status").font(font(10.0)).color(t.muted).w_full().wrap());
    if s.replay_mode && !s.demo {
        header = header.child(button(t, "live-mode", "Live reader", false, |s, _| show_live(s)));
    }
    if !s.replay_mode && !s.messages.is_empty() {
        let mut tools = row().w_full().min_h(36.0).gap(8.0).center_y();
        if s.before.is_some() && !s.demo {
            tools = tools.child(button(t, "load-earlier", if s.loading_older { "Loading earlier…" } else { "Load earlier" }, false, |s, _| load_older(s)));
        } else if !s.demo { tools = tools.child(text("Start of available history").font(font(10.0)).color(t.muted)); }
        if s.messages.len() > 50 {
            tools = tools.child(button(t, "oldest-loaded", "Oldest loaded", false, |s, tx| { tx.scroll_to_y(s.viewport_key(), 0.0); s.away = true; }));
        }
        header = header.child(tools.child(text(format!("{} loaded · virtualized", s.messages.len())).key("loaded-count").font(font(10.0)).color(t.muted).wrap()));
        if let Some(error) = &s.older_error { header = header.child(text(error.clone()).key("history-page-error").role("alert").font(font(11.0)).color(t.danger).w_full().wrap()); }
    }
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
    if !s.replay_mode && s.thread.is_some() {
        header = header.child(row().w_full().gap(8.0)
            .child(text_input(&s.navigation.query, font(11.0)).key("message-find").label("Find words in published messages")
                .placeholder("Find in conversation…", t.muted).color(t.text).grow(1.0).min_w(0.0).h(36.0).padding(8.0).fill(t.ground).radius(8.0)
                .focus_ring(2.0, 2.0, t.ink).single_line().on_edit(|s: &mut State| &mut s.navigation.query)
                .on_submit(|s: &mut State, _: &mut Tx| { let query = s.navigation.query.text.clone(); s.navigation.start(&query); }))
            .child(button(t, "find-message", "Find", false, |s, _| { let query = s.navigation.query.text.clone(); s.navigation.start(&query); }))
            .child(button(t, "cancel-find", "Clear", false, |s, _| s.navigation = Default::default())));
        if !s.navigation.status.is_empty() { header = header.child(text(s.navigation.status.clone()).key("find-status").role("status").font(font(10.0)).color(t.muted).w_full().wrap()); }
    }
    let messages = s.shown_messages();
    let mut document = col().key("message-rows").w_full().max_w(848.0).px(24.0).py(32.0);
    if !messages.is_empty() {
        document = document.growth(GrowthSpec::default()).reveal_selected(true).virtual_selected_row(s.navigation.target.as_deref())
            .virtual_rows(messages.len(), 220.0, |s: &State, i| s.shown_messages()[i].id.as_str().into(), message_row);
    } else {
        document = document.child(text("Select a thread to start reading.").font(font(13.0)).color(t.muted).w_full().wrap());
    }
    let viewport = col().key(s.viewport_key()).w_full().grow(1.0).min_h(0.0).items_center().scroll(ScrollSpec::stick_bottom())
        .on_scroll_tail_gap_if(40.0, |s: &mut State, away| {
            let changed = s.away != away; s.away = away;
            if !away { s.changed_while_away = false; } changed
        }).child(document);
    let mut footer = col().w_full().px(24.0).py(12.0).gap(8.0).border_sides([1.0, 0.0, 0.0, 0.0], t.rule);
    if s.away {
        footer = footer.child(button(t, "jump-latest", if s.changed_while_away { "New text · Jump to latest" } else { "Jump to latest" }, true, |s, tx| {
            tx.scroll_to_bottom(s.viewport_key()); s.navigation.target = None; s.navigation.active = false; s.away = false; s.changed_while_away = false;
        }));
    }
    if s.preferences.diagnostics {
        let metrics = if s.replay_mode { format!("{} chars/s · {} chars · {} updates · {:.1}s active", s.replay.rate, s.replay.delivered, s.replay.updates, s.replay.elapsed) }
            else { format!("Kimaki bridge · {} live upserts/deletes · 500 ms polling", s.live_changes) };
        footer = footer.child(text(s.renderer.clone()).key("renderer-info").font(font(10.0)).color(t.muted).w_full().wrap())
            .child(text(metrics).key("workload-metrics").font(font(10.0)).color(t.muted).w_full().wrap());
    }
    let chrome_motion = Curve::tween(0.26, Easing::cubic(0.22, 1.0, 0.36, 1.0));
    let conversation = col().key("conversation-pane").frame_motion(chrome_motion).grow(1.0).min_w(0.0).h_full().radius(14.0).clip_rounded(14.0).fill(t.surface).border(1.0, t.rule)
        .child(crate::chat_header::view(s)).child(header).child(viewport).child(preview_view(s)).child(composer_view(s))
        .child(if s.preferences.diagnostics || s.away { footer } else { el() });
    // Keep the fixed-width browser mounted so closing clips/slides its existing
    // surface instead of removing it. The slot includes its trailing gutter.
    let hidden = s.preferences.sidebar_hidden;
    let mut browser = crate::shell::browser(s).absolute(0.0, 0.0).offset(if hidden { -430.0 } else { 0.0 }, 0.0)
        .offset_motion(chrome_motion);
    if hidden { browser = browser.inert().a11y_hidden(); }
    let sidebar = el().key("sidebar-slot").w(if hidden { 0.0 } else { 442.0 }).h_full().clip_x().frame_motion(chrome_motion).child(browser);
    let workspace = row().w_full().h_full().padding(12.0).fill(t.ground).child(crate::shell::rail(s))
        .child(el().w(12.0)).child(sidebar);
    el().w_full().h_full().child(workspace.child(conversation)).child(crate::shell::popup(s))
}

fn message_row(s: &State, index: usize) -> El {
    let t = s.preferences.theme(); let messages = s.shown_messages(); let message = &messages[index];
    let start = crate::transcript::group_start(messages, index);
    let end = crate::transcript::group_end(messages, index);
    let assistant = crate::transcript::role(message) == crate::transcript::Role::Assistant;
    let working = assistant && end + 1 == messages.len() && if s.replay_mode { s.replay.running } else { crate::chat_header::working(s) };
    let matched = !s.replay_mode && s.navigation.target.as_deref() == Some(&message.id);
    let mut content = col().grow(1.0).min_w(0.0).gap(0.0).focus_selected(matched);
    if index == start { content = content.child(crate::transcript::metadata(s, message, working)); }
    let body = crate::transcript::body(message);
    if body.is_empty() {
        content = content.child(text(if s.replay.running { "Receiving text…" } else { "Press Play to stream the workload." }).font(font(13.0)).color(t.muted));
    } else {
        let style = MarkdownStyle::neutral(s.preferences.mode == crate::appearance::Mode::Dark).text(t.text).muted(t.muted).link(t.ink)
            .body_font(font(13.0)).code_block_font(font(12.0).mono())
            .heading_font(1, TextStyle::new(19.0, 600.0).lh(28.0)).heading_font(2, TextStyle::new(17.0, 600.0).lh(26.0)).heading_font(3, TextStyle::new(14.0, 600.0).lh(23.0))
            .paragraph_margin(0.0, 14.0).code_block(t.ground, t.rule).code_block_radius(10.0).code_block_padding(16.0, 14.0)
            .inline_code_bg(t.row).inline_code_text(t.ink).selection(t.accent.alpha(0.25));
        let replay_stream = s.replay_mode && message.id == "replay-assistant";
        let markdown = if replay_stream { Markdown::for_stream(StreamSourceKey::new(1, s.replay.epoch, message.body.len())) } else { Markdown::borrowed() };
        let streaming = if s.replay_mode { replay_stream && s.replay.running } else { index + 1 == messages.len() };
        content = content.child(markdown.selectable(true).streaming(streaming).streaming_motion(false).tasks_read_only().scroll_wide(true)
            .render_str(&style, body).key("markdown").w_full());
    }
    for attachment in &message.attachments {
        let Some(thread) = &s.thread else { continue; };
        if ![thread.as_str(), message.id.as_str(), attachment.id.as_str()].iter().all(|id| crate::identity::valid_id(id)) { continue; }
        let url = format!("http://127.0.0.1:{}/api/chat/threads/{thread}/messages/{}/attachments/{}", s.port, message.id, attachment.id);
        let file = attachment.clone(); let message_id = message.id.clone();
        content = content.child(button(t, format!("preview-{}", attachment.id), format!("Preview {}", attachment.filename), false, move |s, _| crate::attachments::open(s, &message_id, &file)))
            .child(button(t, format!("attachment-{}", attachment.id), format!("Open attachment: {} · {} KiB", attachment.filename, attachment.size.div_ceil(1024)), false,
                move |s, tx| { if let Err(e) = tx.open_url_then(&url, |s: &mut State, result, _| { if let Err(e) = result { s.composer.error = Some(e.to_string()); } }) { s.composer.error = Some(e.to_string()); } }));
    }
    if let Some(edited) = &message.edited_at {
        content = content.child(text("edited").key(format!("message-edited-{}", message.id)).help(crate::transcript::timestamp(edited).1).font(font(10.0)).color(t.subtle));
    }
    if index == end && assistant && !working {
        let id = message.id.clone(); let replay_mode = s.replay_mode;
        content = content.child(button(t, format!("copy-{}", message.id), "Copy response text", false, move |s, tx| {
            let messages = if replay_mode { &s.replay.messages } else { &s.messages };
            if let Some(index) = messages.iter().position(|m| m.id == id) {
                let start = crate::transcript::group_start(messages, index);
                tx.copy(messages[start..=index].iter().map(crate::transcript::body).collect::<Vec<_>>().join("\n\n"));
            }
        }));
    }
    if matched { content = content.radius(8.0).fill(t.row).border(2.0, t.ink); }
    row().w_full().gap(16.0).pb(if index == end { 36.0 } else { 8.0 })
        .child(if index == start { crate::transcript::avatar(s, message) } else { el().w(32.0).a11y_hidden() })
        .child(content)
}

fn composer_view(s: &State) -> El {
    let t = s.preferences.theme(); let mut panel = col().key("composer-panel").w_full().max_h(300.0).scroll(ScrollSpec::default()).padding(16.0).gap(8.0);
    if let Some(error) = &s.composer.error { panel = panel.child(text(error.clone()).role("alert").font(font(11.0)).color(t.danger).w_full().wrap()); }
    if s.replay_mode || s.demo || s.thread.is_none() { return panel; }
    let thread = s.thread.as_ref().unwrap(); let mut receipts = col().w_full().gap(6.0);
    for item in s.composer.outgoing.iter().filter(|o| &o.thread == thread).rev().take(5).collect::<Vec<_>>().into_iter().rev() {
        if item.state == "submitted" && !item.message_ids.is_empty() && item.message_ids.iter().all(|id| s.messages.iter().any(|m| &m.id == id)) { continue; }
        receipts = receipts.child(text(format!("{} · {} · {}", if item.delivery == "queue" { "Queue" } else { "Send" }, item.state, item.text.chars().take(110).collect::<String>()))
            .key(format!("delivery-{}", item.id)).role("status").font(font(11.0)).color(if item.terminal() { t.muted } else { t.ink }).w_full().wrap());
        if let Some(error) = &item.error { receipts = receipts.child(text(error.clone()).role("alert").font(font(10.0)).color(t.danger).w_full().wrap()); }
        if item.state == "failed" { let id = item.id.clone(); receipts = receipts.child(button(t, format!("restore-{id}"), "Restore failed prompt (does not send)", false, move |s, _| crate::composer::restore(s, &id))); }
    }
    panel = panel.child(receipts.max_h(100.0).scroll(ScrollSpec::default()));
    if let Some(draft) = s.composer.drafts.get(thread) {
        let draft_thread = thread.clone();
        panel = panel.child(text_input(&draft.text, font(12.0)).key(format!("composer-{thread}")).label("Message draft · Ctrl+Enter sends · Ctrl+Shift+Enter queues")
            .placeholder("Message this thread…", t.muted).color(t.text).w_full().h(84.0).padding(10.0).radius(8.0).fill(t.ground).focus_ring(2.0, 2.0, t.ink).return_inserts_newline(true)
            .on_edit(move |s: &mut State| &mut s.composer.drafts.entry(draft_thread.clone()).or_default().text)
            .on_input_key(|s: &mut State, event: &rune::KeyEvent, _| {
                if event.key == rune::Key::Enter && event.mods.cmd { crate::composer::send(s, if event.mods.shift { "queue" } else { "send" }); return true; } false
            }));
        for file in &draft.files {
            let id = file.id.clone(); let thread = thread.clone();
            panel = panel.child(button(t, format!("remove-{id}"), format!("Remove attachment: {}", file.name), false, move |s, _| {
                s.composer.drafts.entry(thread.clone()).or_default().files.retain(|f| f.id != id);
            }));
        }
    }
    let blocked = s.composer.blocked(thread);
    let empty = s.composer.drafts.get(thread).is_none_or(|draft| draft.text.text.trim().is_empty() && draft.files.is_empty());
    let too_long = s.composer.drafts.get(thread).is_some_and(|draft| draft.text.text.encode_utf16().count() > 50_000);
    panel.child(row().w_full().gap(8.0).center_y()
        .child(button(t, "attach-files", if s.composer.uploading { "Uploading…" } else { "Attach files" }, false, crate::composer::attach).disabled(s.composer.uploading))
        .child(text(if blocked { "Delivery/upload pending · do not resend" } else if too_long { "Message exceeds 50,000-character limit" } else if empty { "Write a message or attach files" } else { "Enter adds a line · Ctrl+Enter sends" }).font(font(10.0)).color(t.muted).grow(1.0).min_w(0.0).wrap())
        .child(button(t, "send-message", "Send", true, |s, _| crate::composer::send(s, "send")).disabled(blocked || empty || too_long))
        .child(button(t, "queue-message", "Queue", false, |s, _| crate::composer::send(s, "queue")).disabled(blocked || empty || too_long)))
}
fn preview_view(s: &State) -> El {
    if !s.preview.open { return el(); } let t = s.preferences.theme();
    let mut preview = col().key("attachment-preview").w_full().padding(12.0).gap(6.0).fill(t.ground)
        .child(row().w_full().gap(8.0).child(text(s.preview.title.clone()).font(font(12.0)).color(t.text).grow(1.0).min_w(0.0).wrap())
            .child(button(t, "close-preview", "Close preview", false, |s, tx| { s.preview.close(); tx.focus("message-find", true); })))
        .child(text(s.preview.status.clone()).role("status").font(font(10.0)).color(t.muted).w_full().wrap());
    if let Some(image) = &s.preview.image {
        preview = preview.child(el().key("preview-image").role("image").label(s.preview.title.clone()).w_full().h(180.0).pixels_fit(image.pixels(), rune::SurfaceFit::Fit));
        if let Some(error) = image.error() { preview = preview.child(text(error.to_string()).role("alert").font(font(10.0)).color(t.danger)); }
    }
    if let Some(value) = &s.preview.text { preview = preview.child(col().w_full().h(160.0).scroll(ScrollSpec::default()).child(text(value.clone()).selectable(true).font(font(11.0)).color(t.text).w_full().wrap())); } preview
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
    fn closes_and_opens_without_changing_rail_geometry() {
        let mut rt = runtime(false, false);
        assert_eq!(width(&rt), 442.0);
        toggle(&mut rt); advance(&mut rt, 5);
        let middle = width(&rt);
        assert!(middle > 0.0 && middle < 442.0, "closing width: {middle}");
        assert_eq!(rt.presented("workspace-rail").unwrap().0, [12.0, 12.0, 64.0, 916.0]);
        advance(&mut rt, 25);
        assert!(width(&rt).abs() < 0.1);
        assert!((rt.presented("conversation-pane").unwrap().0[0] - 88.0).abs() < 0.1);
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
    fn opening_search_does_not_wait_for_the_sidebar_animation() {
        let mut rt = runtime(true, false);
        let (x, y) = rt.find("rail-search").unwrap();
        rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(0.0);
        assert!((width(&rt) - 442.0).abs() < 0.1);
        assert!(rt.state.finder.active);
    }
}
