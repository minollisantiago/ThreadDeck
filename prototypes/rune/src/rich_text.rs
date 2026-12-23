//! Electron-derived Markdown styling and acknowledged clipboard actions.
use crate::{State, appearance::{Mode, Theme}, client::Message, shell, transcript};
use rune::{El, TextStyle, Tx, col, el, row, text};
use rune_kit::{Markdown, MarkdownStyle, markdown::StreamSourceKey};
use std::time::Duration;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub enum Phase { #[default] Idle, Pending, Copied, Failed }
#[derive(Default)]
pub struct Feedback { pub key: String, pub phase: Phase, deadline: Option<f64> }
impl Feedback {
    fn finish(&mut self, requested: u64, current: u64, key: &str, result: Result<(), String>) {
        if requested != current || self.key != key { return; }
        self.phase = if result.is_ok() { Phase::Copied } else { Phase::Failed };
    }
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        if self.phase != Phase::Copied { return false; }
        let end = *self.deadline.get_or_insert(now + 1.8);
        if now >= end { *self = Self::default(); return true; }
        tx.wake_after(Duration::from_secs_f64((end - now).max(0.01))); false
    }
}
fn copy(s: &mut State, tx: &mut Tx, key: String, source: String) {
    if s.clipboard.phase == Phase::Pending { return; }
    s.clipboard = Feedback { key: key.clone(), phase: Phase::Pending, ..Default::default() };
    let generation = s.generation;
    tx.copy_then(source, move |s: &mut State, result, _| {
        s.clipboard.finish(generation, s.generation, &key, result.map_err(|e| e.to_string()));
    });
}
fn control(t: Theme, key: String, phase: Phase, source: String, icon: El) -> El {
    let button = el().key(key.clone()).role("button").label("Copy Markdown")
        .help(if phase == Phase::Copied { "Copied!" } else { "Copy published Markdown" }).focusable(true)
        .size(30.0, 30.0).radius(8.0).center().hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
        .child(icon).disabled(phase == Phase::Pending);
    crate::dialogs::press(button, move |s, tx| copy(s, tx, key.clone(), source.clone()))
}
fn phase(s: &State, key: &str) -> Phase { if s.clipboard.key == key { s.clipboard.phase } else { Phase::Idle } }

// Keep both glyphs mounted so the outgoing and incoming transitions can overlap
// and reverse. Override Rune's reduced-motion fade: Electron switches instantly.
fn code_icons(key: &str, copied: bool, copy: El, checks: El, reduced: bool) -> El {
    let layer = |icon: El, suffix: &str, visible: bool, hidden_scale: f32| {
        let icon = icon.key(format!("{key}-{suffix}")).absolute(0.0, 0.0)
            .opacity(if visible { 1.0 } else { 0.0 })
            .scale(if visible { 1.0 } else { hidden_scale });
        if reduced { return icon.instant_changes(); }
        icon.opacity_motion(rune::Curve::tween(0.28, rune::Easing::cubic(0.25, 0.1, 0.25, 1.0)))
            .scale_motion(rune::Curve::tween(0.28, rune::Easing::cubic(0.2, 0.8, 0.2, 1.0)))
    };
    el().size(16.0, 16.0).a11y_hidden()
        .child(layer(copy, "idle", !copied, 0.65))
        .child(layer(checks, "success", copied, 0.75))
}
fn copy_warning(t: Theme, label: &str) -> El {
    const WARNING: rune::Icon = rune::Icon { name: "copy-warning", view: 24.0,
        body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.46 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3ZM12 9v4m0 4h.01"/></g>"# };
    row().role("status").label(label).min_w(0.0).gap(6.0).px(2.0)
        .child(rune::icon(&WARNING,14.0).color(t.warning).mt(2.0).a11y_hidden())
        .child(text(label).font(TextStyle::new(11.0,400.0).lh(17.6)).color(t.warning).grow(1.0).min_w(0.0).wrap_anywhere())
}
pub fn response_copy(s: &State, group: &[Message]) -> El {
    let Some(message) = group.last() else { return el(); };
    let chunks = group.iter().map(transcript::body).filter(|body| !body.trim().is_empty());
    if chunks.clone().next().is_none() { return el(); }
    // Preserve the measured row while checking restored history for freshness.
    if !s.replay_mode && s.transcript_stale { return el().h(40.0).a11y_hidden(); }
    let source = chunks.collect::<Vec<_>>().join("\n\n");
    let key = format!("copy-{}", message.id); let p = phase(s, &key); let t = s.preferences.theme();
    let mut out = row().w_full().pt(10.0).center_y().gap(8.0).child(control(t, key, p, source,
        shell::icon(s, if p == Phase::Copied { "Check" } else { "Copy" }, 15.0, if p == Phase::Copied { t.ink } else { t.subtle })));
    if p == Phase::Copied { out = out.child(el().role("status").label("Markdown copied").absolute(0.0, 0.0).size(1.0, 1.0)); }
    if p == Phase::Failed { out = out.child(copy_warning(t, "Couldn’t copy Markdown. Try again.").grow(1.0)); }
    out
}
pub fn style(s: &State) -> MarkdownStyle {
    let t = s.preferences.theme();
    MarkdownStyle::neutral(s.preferences.mode == Mode::Dark).text(t.muted).muted(t.subtle).link(t.ink)
        .body_font(if crate::responsive::small(s){TextStyle::new(13.0,400.0).lh(24.05)}else{TextStyle::new(14.0, 400.0).lh(25.9)}).strong_color(t.text).strong_weight(600.0)
        .code_block_font(TextStyle::new(12.0, 400.0).lh(22.8).mono()).code_block_text(t.text)
        // Chromium computed values from the index + conversation bundles: h1
        // retains the global 1.25 line height; h2-h4 inherit Markdown's 1.85.
        .heading_color(t.text).heading_font(1, TextStyle::new(22.0, 600.0).lh(27.5).tracking(-0.4))
        .heading_font(2, TextStyle::new(19.0, 600.0).lh(35.15).tracking(-0.4)).heading_font(3, TextStyle::new(16.0, 600.0).lh(29.6).tracking(-0.4))
        .heading_font(4,TextStyle::new(14.0,600.0).lh(25.9).tracking(-0.4))
        .heading_margin(1, 16.0, 12.0).heading_margin(2, 16.0, 12.0).heading_margin(3, 16.0, 12.0).heading_margin(4,16.0,12.0)
        .paragraph_margin(0.0, 16.0).list(22.0, 0.0).list_margin(12.0,20.0).list_markers_outside(true)
        // The code-frame hook supplies the full 52/26 vertical inset; a second
        // inner inset would double-pad every fenced block.
        .code_block(t.surface, t.rule).code_block_radius(12.0).code_block_padding(20.0, 0.0).code_margin(18.0,18.0).syntax_highlight(false)
        .inline_code_font(1.0,400.0).inline_code_pad(0.0).inline_code_bg(rune::Color::TRANSPARENT).inline_code_text(t.muted).shortcut_keycaps(false)
        .quote(t.accent, 0.0, 0.0, t.muted).quote_margin(20.0,20.0)
        .table(t.rule, t.surface).table_outline(None).table_header_text(t.text).table_header_weight(700.0)
        .table_font(TextStyle::new(12.0, 400.0).lh(22.2)).table_cell_padding(12.0, 10.0).table_header_pad(12.0,10.0).table_tabular_figures(false)
        .table_margin(20.0, 20.0).rule(t.rule).selection(t.accent.alpha(0.25))
}
pub fn view(s: &State, message: &Message, index: usize) -> El {
    render(s, &message.id, transcript::body(message), if s.replay_mode { message.id == "replay-assistant" && s.replay.running } else { index + 1 == s.shown_messages().len() },
        (s.replay_mode && message.id == "replay-assistant").then_some((s.replay.epoch, message.body.len())))
}
pub fn fragment(s: &State, key: &str, source: &str, streaming: bool) -> El { render(s, key, source, streaming, None) }
fn render(s: &State, key: &str, source: &str, streaming: bool, stream: Option<(u64, usize)>) -> El {
    let t = s.preferences.theme();
    let md = if let Some((epoch, len)) = stream { Markdown::for_stream(StreamSourceKey::new(1, epoch, len)) } else { Markdown::borrowed() };
    let id = key.to_owned(); let copied_key = s.clipboard.key.clone(); let active = s.clipboard.phase;
    let copy_icon = shell::icon(s, "Copy", 16.0, t.subtle); let check_icon = shell::icon(s, "CheckCheck", 16.0, t.accent);
    let reduced = s.transcript_reduced_motion.get();
    // Rune numbers ordinary and diff fences independently, starting at zero.
    let code_frame = move |card: El, kind: &str, block: usize, source: &str| {
        let key = format!("copy-code-{id}-{kind}{block}"); let p = if copied_key == key { active } else { Phase::Idle };
        let icons = code_icons(&key, p == Phase::Copied, copy_icon.clone(), check_icon.clone(), reduced);
        let name = if p == Phase::Copied { "Code copied" } else { "Copy code" };
        // Rune's frame source omits the final line break React Markdown puts
        // inside <pre>. Restore it for the clipboard without changing layout.
        let mut code = source.to_owned();
        if !code.is_empty() { code.push('\n'); }
        let button = control(t, key, p, code, icons).size(36.0,36.0).label(name).help(name)
            .pin(None, Some(10.0), Some(10.0), None);
        let mut frame = el().w_full().child(card.key(format!("code-card-{id}-{kind}{block}")).pt(52.0).pb(26.0)).child(button);
        if p == Phase::Failed { frame = col().w_full().child(frame).child(copy_warning(t, "Couldn’t copy code. Try again.").w_full().mt(8.0)); }
        frame
    };
    let diff_frame = code_frame.clone();
    md.selectable(true).streaming(streaming)
        .quote_frame(move|quote,_|crate::accent_card::frame("",8.0,t.surface,t.accent).px(17.0).py(12.0).child(quote))
        .streaming_motion(false).tasks_read_only().scroll_wide(true).wrap_anywhere(true)
        .code_frame_key((key, &s.clipboard.key, s.clipboard.phase, t.accent, reduced, s.preferences.mode == Mode::Dark))
        .code_frame(move |card, c| code_frame(card, "", c.index, c.source))
        .diff_frame(move |card, c| diff_frame(card, "diff-", c.index, c.source))
        .link_targets(|value| markdown_link(value).is_some())
        .on_link_tx(open_link).render_str(&style(s), source).key(format!("markdown-{key}")).w_full()
}
pub fn safe_link(value: &str) -> Option<url::Url> {
    let url = url::Url::parse(value).ok()?;
    (["http", "https"].contains(&url.scheme()) && url.host_str().is_some() && url.username().is_empty() && url.password().is_none()).then_some(url)
}
fn markdown_link(value: &str) -> Option<url::Url> {
    safe_link(value).filter(|url| url.scheme() == "https")
}
fn open_link(s: &mut State, value: &str, tx: &mut Tx) {
    let Some(url) = markdown_link(value) else { return; };
    if url.scheme() == "https" && url.host_str() == Some("discord.com") && url.port().is_none() && url.query().is_none() && url.fragment().is_none() {
        let path: Vec<_> = url.path().trim_end_matches('/').split('/').collect();
        if let ["", "channels", guild, thread] = path.as_slice() {
            let session = s.projects.iter().flat_map(|p| &p.sessions).find(|item| item.guild_id.as_deref() == Some(*guild) && item.thread_id.as_deref() == Some(*thread)).cloned();
            if let Some(session) = session { crate::open_thread(s, session, tx); return; }
        }
    }
    let generation = s.generation;
    if let Err(error) = tx.open_url_then(url.as_str(), move |s: &mut State, result, _| {
        if s.generation == generation { if let Err(error) = result { s.composer.error = Some(format!("Could not open link: {error}")); } }
    }) { s.composer.error = Some(format!("Could not open link: {error}")); }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn group_copy_skips_empty_chunks_and_retries_with_latest_edit() {
        let mut s = crate::initial();
        s.transcript_stale = false;
        s.messages = crate::replay::stress_messages().into_iter().take(3).collect();
        s.messages[0].body = "## Answer".into();
        s.messages[1].body.clear();
        s.messages[2].body = "```ts\nconst x = 1\n```".into();
        let mut rt = rune::Runtime::new(s, |s,_| response_copy(s, &s.messages), (400.0, 100.0), rune::Env::new(true,1.0));
        let key = "copy-stress-0002";
        rt.frame(0.0);
        rt.click(key);
        assert_eq!(rt.take_copy_request().as_deref(), Some("## Answer\n\n```ts\nconst x = 1\n```"));
        rt.update(|s,_| {
            s.clipboard.finish(s.generation, s.generation, key, Err("denied".into()));
            s.messages[0].body = "**Updated**".into();
        });
        rt.frame(0.016);
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Couldn’t copy Markdown. Try again.")));
        rt.click(key);
        assert_eq!(rt.take_copy_request().as_deref(), Some("**Updated**\n\n```ts\nconst x = 1\n```"));
        rt.update(|s,_| for message in &mut s.messages { message.body.clear(); });
        rt.frame(0.016);
        assert!(rt.find(key).is_none());
    }
    #[test] fn cross_block_selection_and_code_clipboard_keep_text_boundaries() {
        let mut rt = rune::Runtime::new(crate::initial(), |s, _| col().w_full().child(fragment(s,"sample",
            "## Heading\n\nCafé **東京**\n\n> Quoted\n\n```rust\nlet x = 42;\n  run();\n```\n\nAfter",false)),
            (500.0, 600.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt.update(|_, tx| tx.select_all_text("markdown-sample"));
        rt.frame(0.016);
        let selection = rt.selected_text().unwrap();
        assert_eq!(selection, "Heading\n\nCafé 東京\n\nQuoted\n\nlet x = 42;\n  run();\n\nAfter");
        rt.click("copy-code-sample-0");
        assert_eq!(rt.take_copy_request().as_deref(), Some("let x = 42;\n  run();\n"));
    }
    #[test] fn keyboard_copy_targets_the_right_fence_and_keeps_blank_lines() {
        let mut rt = rune::Runtime::new(crate::initial(), |s, _| col().w_full().child(fragment(s,"sample",
            "```txt\nfirst\n```\n\n```diff\n- old\n+ café\n\n```", false)),
            (500.0, 600.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus("copy-code-sample-diff-0", true));
        rt.frame(0.016);
        assert!(rt.find("copy-code-sample-0").is_some());
        rt.key(rune::Key::Enter.into());
        rt.frame(0.016);
        assert_eq!(rt.take_copy_request().as_deref(), Some("- old\n+ café\n\n"));
    }
    #[test] fn wrapped_markdown_selection_preserves_unicode_and_inert_link_labels() {
        assert!(markdown_link("http://example.com").is_none());
        assert!(markdown_link("https://user@example.com").is_none());
        assert!(markdown_link("https://example.com").is_some());
        let mut rt = rune::Runtime::new(crate::initial(), |s, _| col().w_full().child(fragment(s, "sample",
            "**Café** [東京](http://example.com) · [docs](https://example.com) · `cargo test`", false)),
            (180.0, 300.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt.update(|_, tx| tx.select_all_text("markdown-sample"));
        rt.frame(0.016);
        assert_eq!(rt.selected_text().as_deref(), Some("Café 東京 · docs · cargo test"));
    }
    #[test] fn links_reject_local_files_scripts_and_credentials() {
        for value in ["file:///C:/private.txt", "javascript:alert(1)", "data:text/html,bad", "https://user:pass@example.com", "not a URL"] { assert!(safe_link(value).is_none()); }
        assert!(safe_link("https://example.com/path?q=x").is_some());
    }
    #[test] fn copy_feedback_acknowledges_failure_and_ignores_old_threads() {
        let mut feedback = Feedback { key: "code-1".into(), phase: Phase::Pending, ..Default::default() };
        feedback.finish(1, 2, "code-1", Ok(())); assert_eq!(feedback.phase, Phase::Pending);
        feedback.finish(2, 2, "code-2", Ok(())); assert_eq!(feedback.phase, Phase::Pending);
        feedback.finish(2, 2, "code-1", Err("Clipboard unavailable".into())); assert_eq!(feedback.phase, Phase::Failed);
        feedback.finish(2, 2, "code-1", Ok(())); assert_eq!(feedback.phase, Phase::Copied);
    }
    #[test]fn heading_metrics_and_code_copy_name_match_the_computed_electron_styles(){
        let mut s=crate::initial();s.demo=true;
        let mut rt=rune::Runtime::new(s,|s,_|el().w_full().child(fragment(s,"fixture","# Main\n\n## Secondary\n\n### Third\n\n#### Fourth\n\n```rust\nlet value = 1;\n```",false)),(800.0,800.0),rune::Env::new(true,1.0));rt.frame(0.0);
        let elements=rt.elements();
        for(label,height)in[("Main",27.5),("Secondary",35.15),("Third",29.6),("Fourth",25.9)]{
            let style=elements.iter().find(|e|e.text.as_deref()==Some(label)).unwrap().text_style.as_ref().unwrap();assert!((style.line_height-height).abs()<0.01,"{label}");
        }
        let code=rt.presented("code-card-fixture-0").unwrap().0;
        assert!((100.0..105.0).contains(&code[3]),"One code line needs 52px + 26px padding exactly once: {code:?}");
        rt.update(|s,_|s.clipboard=Feedback{key:"copy-code-fixture-0".into(),phase:Phase::Copied,..Default::default()});rt.frame(0.0);
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("copy-code-fixture-0")&&e.label.as_deref()==Some("Code copied")));
    }
    #[test]
    fn code_success_crossfades_only_on_acknowledgement_and_respects_reduced_motion() {
        for reduced in [false, true] {
            let mut s = crate::initial(); s.demo = true;
            let mut rt = rune::Runtime::new(s, |s,cx| {
                s.transcript_reduced_motion.set(cx.is_reduced_motion());
                fragment(s, "fixture", "```\ncopy this\n```", false)
            },
                (500.0, 300.0), rune::Env::new(true, 1.0));
            rt.set_system_reduced_motion(reduced);
            let key = "copy-code-fixture-0";
            let opacity = |rt: &rune::Runtime<State>, suffix: &str| rt.presented(&format!("{key}-{suffix}")).unwrap().1;
            rt.frame(0.0);
            rt.update(|s,_| s.clipboard = Feedback { key: key.into(), phase: Phase::Pending, ..Default::default() });
            rt.frame(0.0);
            assert_eq!(opacity(&rt,"success"), 0.0);
            rt.update(|s,_| s.clipboard.finish(1, 1, key, Ok(())));
            rt.frame(0.0);
            for _ in 0..7 { rt.frame(0.02); }
            let check = opacity(&rt,"success");
            assert!((opacity(&rt,"idle") + check - 1.0).abs() < 0.01);
            if reduced { assert_eq!(check, 1.0); } else { assert!((0.65..0.95).contains(&check), "{check}"); }
            for _ in 0..9 { rt.frame(0.02); }
            assert_eq!(opacity(&rt,"success"), 1.0);
            rt.update(|s,_| s.clipboard = Feedback::default());
            rt.frame(0.0);
            for _ in 0..16 { rt.frame(0.02); }
            assert_eq!(opacity(&rt,"idle"), 1.0);
        }
    }
}
