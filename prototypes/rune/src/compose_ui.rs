//! Compact prompt editor. Delivery rules live in composer.rs, never in visuals.
use crate::{State, appearance, client::Message, composer, shell};
use rune::{El, ScrollSpec, TextStyle, Tx, auto_grow, col, el, row, text, text_input};
#[path="editor_completion.rs"] mod completion;
fn font(size: f32) -> TextStyle { TextStyle::new(size, 500.0).lh(size * 1.8) }
pub fn jump_latest(s: &mut State, tx: &mut Tx) {
    s.navigation.target = None;
    s.navigation.active = false;
    s.away = false;
    s.changed_while_away = false;
    if s.composer.expanded {
        // Restore the transcript at the new prompt, not the saved reading anchor.
        s.composer.editor_away = false;
        s.composer.editor_anchor = None;
        toggle(s, tx);
    } else {
        tx.scroll_to_bottom(s.viewport_key());
    }
}
pub fn toggle(s: &mut State, tx: &mut Tx) {
    if s.draft_key().is_none() || s.demo || s.replay_mode { return; }
    s.composer.editor_prefix = None;
    s.composer.editor_layout.completion=None;
    s.composer.editor_layout.pairs.clear();
    s.composer.expanded = !s.composer.expanded;
    if !s.composer.expanded && let Some(key)=s.draft_key().cloned() && let Some(draft)=s.composer.drafts.get_mut(&key) {
        draft.text.clear_replacements();
    }
    s.composer.vim_editor = None;
    if s.composer.expanded {
        s.composer.editor_away = s.away; let generation = s.generation;
        tx.read_anchor("message-rows", move |s: &mut State, anchor, _| { if generation == s.generation && s.composer.expanded { s.composer.editor_anchor = anchor; } });
    } else {
        s.away = s.composer.editor_away;
        if s.away && let Some((key, offset)) = s.composer.editor_anchor.take().filter(|(key, _)| s.messages.iter().any(|m| &m.id == key)) { tx.scroll_key_to(key, offset); }
        else { tx.scroll_to_bottom(s.viewport_key()); }
    }
    if let Some(thread) = s.draft_key() { tx.focus(format!("composer-{thread}"), true); }
}
pub fn input_key(s: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    if s.draft_key().is_none() || s.demo || s.replay_mode || s.preview.open || s.project_browser.open || s.rename.open || s.shell.popup.is_some() { return false; }
    let quick_submit = event.key == rune::Key::Enter && !event.mods.shift && crate::audio_recording::capturing(s);
    if event.mods.ctrl && !event.mods.alt && !event.mods.logo
        && (quick_submit || matches!(event.key,rune::Key::Command('r'|'R')) || matches!(&event.key,rune::Key::Text(v) if v.eq_ignore_ascii_case("r"))) {
        s.composer.editor_prefix = None;
        if !s.conversation_visible() || s.finder.active || s.models.open || s.commands.open || crate::responsive::is_open(s)
            || crate::finder::composing(s) || crate::attachments::is_document_preview(s) { return false; }
        // Leave Ctrl+R to Vim (redo / insert register), and don't record from other text fields.
        if tx.text_focused() && (!tx.focused().is_some_and(|key| key.starts_with("composer-"))
            || (!quick_submit && !event.mods.shift && s.composer.expanded && s.preferences.vim_enabled())) { return false; }
        if tx.key_repeat() { return true; }
        if event.mods.shift {
            if crate::screen_prompt::available() { crate::screen_prompt::start(s, tx); }
        } else if crate::audio_recording::capturing(s) {
            crate::audio_recording::finish(s, quick_submit);
        } else if !s.voice_call.active() && !s.composer.screen.active() && s.draft_key().is_some_and(|key| !s.composer.screen.ready(key)) {
            crate::audio_recording::start(s, tx);
        }
        return true;
    }
    let p = matches!(&event.key, rune::Key::Text(value) if value.eq_ignore_ascii_case("p")) || matches!(event.key, rune::Key::Command('p' | 'P'));
    let ctrl = event.mods.cmd || event.mods.ctrl;
    if !p || event.mods.shift || event.mods.alt {
        s.composer.editor_prefix = None;
        return false;
    }
    if tx.key_repeat() { return ctrl; }
    // Complete the chord before handling a new focus shortcut: Ctrl may
    // still be down when the user taps P a second time.
    if s.composer.editor_prefix.take().is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(550)) {
        toggle(s, tx);
        return true;
    }
    if ctrl {
        s.composer.editor_prefix = Some(std::time::Instant::now());
        if let Some(key) = s.draft_key() { tx.focus(format!("composer-{key}"), true); }
        return true;
    }
    false
}
fn vim_key(s: &mut State, event: &rune::KeyEvent) -> bool {
    use modalkit::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    if !s.composer.expanded || !s.preferences.vim_enabled() { return false; }
    let Some(thread) = s.draft_key().cloned() else { return false; };
    let Some(draft) = s.composer.drafts.get_mut(&thread) else { return false; };
    if draft.text.is_composing() { return false; }
    if s.composer.vim_editor.as_ref().is_none_or(|(key, _)| key != &thread) {
        s.composer.vim_editor = Some((thread, crate::vim_editor::Editor::new(&draft.text)));
    }
    let editor = &mut s.composer.vim_editor.as_mut().unwrap().1;
    editor.wrap_width = s.composer.editor_layout.wrap_width;
    // Windows reserves Ctrl+V for the real native clipboard in every mode.
    // Ctrl+Q is the conventional Windows Vim block-selection alias; translate
    // only this alias into the mature engine's existing Ctrl+V grammar.
    if (event.mods.ctrl || event.mods.cmd) && !event.mods.shift && !event.mods.alt && !event.mods.logo
        && (matches!(event.key, rune::Key::Command('q')) || matches!(&event.key, rune::Key::Text(value) if value.eq_ignore_ascii_case("q")))
        && matches!(editor.mode(), modalkit::env::vim::VimMode::Normal | modalkit::env::vim::VimMode::Visual | modalkit::env::vim::VimMode::Select | modalkit::env::vim::VimMode::OperationPending) {
        editor.key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::CONTROL).into(), &mut draft.text);
        return true;
    }
    if event.mods.cmd && (matches!(event.key, rune::Key::Command('z')) || matches!(&event.key, rune::Key::Text(value) if value.eq_ignore_ascii_case("z"))) {
        editor.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE).into(), &mut draft.text);
        editor.key(KeyEvent::new(if event.mods.shift { KeyCode::Char('r') } else { KeyCode::Char('u') }, if event.mods.shift { KeyModifiers::CONTROL } else { KeyModifiers::NONE }).into(), &mut draft.text);
        return true;
    }
    // Keep platform clipboard/select-all operations in the native field. Imported
    // changes retain engine undo/registers; neither clipboard path can submit.
    if event.mods.cmd && (matches!(event.key, rune::Key::Command('a' | 'c' | 'v' | 'x')) || matches!(&event.key, rune::Key::Text(value) if ["a", "c", "v", "x"].iter().any(|key| value.eq_ignore_ascii_case(key)))) { return false; }
    // Pointer/select-all/Shift navigation produces native half-open selections,
    // not Vim Visual selections. Let the native field replace/delete those ranges
    // in Insert/Replace; the next modal key imports its exact text and caret group.
    // Never delete eagerly on import: Escape/navigation must preserve selected text.
    if editor.mode() == modalkit::env::vim::VimMode::Insert && !event.mods.cmd && !event.mods.ctrl && !event.mods.alt && !event.mods.logo {
        let selected = draft.text.carets().iter().any(|caret| caret.anchor != caret.focus);
        let navigation = matches!(event.key, rune::Key::Left | rune::Key::Right | rune::Key::Up | rune::Key::Down | rune::Key::Home | rune::Key::End);
        if navigation && (selected || event.mods.shift)
            || selected && matches!(event.key, rune::Key::Text(_) | rune::Key::Backspace | rune::Key::Delete | rune::Key::Enter) { return false; }
    }
    if event.mods.alt || event.mods.logo { return false; }
    let code = match &event.key {
        rune::Key::Text(value) if value.chars().count() == 1 => KeyCode::Char(value.chars().next().unwrap()),
        rune::Key::Command(ch) => KeyCode::Char(*ch),
        rune::Key::Escape => KeyCode::Esc, rune::Key::Enter => KeyCode::Enter,
        rune::Key::Backspace => KeyCode::Backspace, rune::Key::Delete => KeyCode::Delete,
        rune::Key::Left => KeyCode::Left, rune::Key::Right => KeyCode::Right,
        rune::Key::Up => KeyCode::Up, rune::Key::Down => KeyCode::Down,
        rune::Key::Home => KeyCode::Home, rune::Key::End => KeyCode::End,
        // Tab/Shift+Tab retain the native focus traversal rather than trapping a
        // keyboard user in a modal field. Insert a literal tab through paste.
        rune::Key::Tab => return false,
        _ => return false,
    };
    let mut modifiers = KeyModifiers::NONE;
    if event.mods.ctrl || event.mods.cmd { modifiers |= KeyModifiers::CONTROL; }
    // Text already carries Shift/caps/layout. Crossterm shifted text is literal.
    if event.mods.shift && !matches!(code, KeyCode::Char(_)) { modifiers |= KeyModifiers::SHIFT; }
    editor.key(KeyEvent::new(code, modifiers).into(), &mut draft.text);
    true
}
fn toggle_vim(s: &mut State, tx: &mut Tx) {
    let previous = s.preferences.vim;
    s.preferences.vim = Some(!s.preferences.vim_enabled());
    match appearance::save(&s.preferences) {
        Ok(()) => { s.composer.vim_editor = None; s.composer.editor_layout.pairs.clear(); },
        Err(error) => { s.preferences.vim = previous; s.composer.error = Some(format!("Vim preference was not saved: {error}")); },
    }
    if let Some(thread) = s.draft_key() { tx.focus(format!("composer-{thread}"), true); }
}
pub fn view(s: &State) -> El {
    if s.replay_mode || s.demo || s.draft_key().is_none() { return el(); }
    let t = s.preferences.theme(); let thread = s.draft_key().unwrap(); let draft = s.composer.drafts.get(thread);
    let problem = s.draft_store.problem(thread);
    let draft_problem = problem.is_some();
    let audio_problem = draft.and_then(|d| crate::audio_prompt::problem(&d.text.text, &d.files, s.controls.supports("audio-prompt")));
    let blocked = audio_problem.is_some() || s.composer.blocked(thread) || s.composer_stale() || !s.controls.supports("prompt") || problem.is_some() || draft.is_some_and(|d| d.files.iter().any(|f| !f.available));
    let empty = !s.composer.screen.ready(thread) && draft.is_none_or(|d| d.text.text.trim().is_empty() && d.files.is_empty());
    let count = draft.map_or(0, |d| d.text.text.encode_utf16().count());
    let too_long = count > 50_000;
    let small=crate::responsive::small(s);
    let mut panel = col().key("composer-panel").role("region").label("Prompt composer").w_full().max_w(930.0).px(if small{12.0}else{34.0}).pb(if small{12.0}else{14.0});
    if s.composer.expanded {
        panel = panel.max_w(f32::MAX).grow(1.0).min_h(0.0).h_full().label("Expanded prompt editor")
            .child(row().key("expanded-editor-heading").w_full().py(22.0).justify_end()
                .child(row().key("restore-compact-composer").role("button").label("Back to chat").focusable(true).gap(10.0).center_y().focus_ring(2.0, 2.0, t.ink)
                    .child(text("Back to chat").font(TextStyle::new(12.0,400.0).lh(18.0)).color(t.muted))
                    .child(el().px(4.0).py(2.0).radius(4.0).border(1.0,t.rule).child(text("Ctrl P · P").font(TextStyle::new(9.0,400.0).lh(13.5)).color(t.subtle))).on_press(toggle)));
    }
    if let Some(error) = &s.composer.error { panel = panel.child(text(error.clone()).role("alert").font(font(11.0)).color(t.danger).w_full().wrap()); }
    let show_connection = (s.composer.expanded || crate::ui::recovery::error(s).is_none()) && !s.controls.supports("prompt");
    if show_connection {
        panel = panel.child(crate::session_controls::connection(s));
    }
    if let Some(status) = &s.controls.status { panel = panel.child(text(status.clone()).key("session-control-status").role("status").font(font(11.0)).color(t.subtle).w_full().wrap()); }
    if let Some(problem) = problem {
        panel = panel.child(text(problem).key("draft-store-error").role("alert").font(font(11.0)).color(t.danger).w_full().wrap())
            .child(row().gap(12.0)
                .child(el().key("reload-draft").role("button").label("Reload saved draft").focusable(true).min_h(30.0).focus_ring(2.0, 2.0, t.ink).child(text("Reload saved draft").font(font(11.0)).color(t.ink)).disabled(s.draft_store.loading()).on_press(|s: &mut State| crate::draft_store::reload(s)))
                .child(el().key("keep-draft").role("button").label("Keep this draft").focusable(true).min_h(30.0).focus_ring(2.0, 2.0, t.ink).child(text("Keep this draft").font(font(11.0)).color(t.ink)).on_press(|s: &mut State| { if let Some(thread) = s.draft_key().cloned() { s.draft_store.keep(&thread); } })));
    }
    if let Some(error) = &s.downloads.error { panel = panel.child(text(error.clone()).key("download-error").role("alert").font(font(11.0)).color(t.danger).w_full().wrap()); }
    if let Some(status) = &s.downloads.status { panel = panel.child(text(status.clone()).key("download-status").role("status").font(font(11.0)).color(t.subtle).w_full().wrap()); }
    if s.commands.open&&s.commands.inline {panel=panel.child(crate::command_picker::modal(s));}
    // Keep the border slot clear of Reconnect, recovery messages and inline commands
    // even when the badge is idle, so activity changes never move the editor.
    if show_connection || s.composer.error.is_some() || s.controls.status.is_some() || draft_problem
        || s.downloads.error.is_some() || s.downloads.status.is_some() || (s.commands.open && s.commands.inline) {
        panel = panel.child(el().h(18.0));
    }
    let capturing = crate::audio_recording::capturing(s) && s.composer.recording.target.as_ref() == Some(thread);
    let feedback = if draft_problem { Some("Resolve the saved-draft conflict/error before sending".into()) }
        else if draft.is_some_and(|d| d.files.iter().any(|f| !f.available)) { Some("Reattach restored files before sending".into()) }
        else if crate::ui::loading::visible(s) && s.history_error.is_none() { None }
        else if s.composer_stale() { Some("Backend data unavailable or stale · reconnect before sending".into()) }
        else if audio_problem.is_some() { audio_problem }
        else if too_long { Some(format!("{count} / 50,000 characters · over limit")) }
        else if blocked && !capturing { Some("Delivery/upload pending · do not resend".into()) }
        else { None };
    let mut warnings = col().w_full().gap(5.0).px(20.0).pb(18.0);
    let mut has_warning = false;
    for (key, role, message) in [
        ("recording-attachment-warning", "alert", (capturing && s.composer.recording.attachment_blocked).then_some("Stop or cancel your recording before attaching another file.")),
        ("upload-protection-error", "alert", s.upload_refs.error.as_deref()),
        ("upload-storage-error", "alert", crate::upload_storage::inline_error(s)),
        ("composer-feedback", "status", feedback.as_deref()),
    ] {
        if let Some(message) = message {
            has_warning = true;
            warnings = warnings.child(text(message).key(key).role(role).font(TextStyle::new(12.0,400.0).lh(18.0))
                .color(t.warning).w_full().wrap_anywhere());
        }
    }
    if has_warning { panel = panel.child(warnings); }
    let mut editor = col().key("composer-box").w_full().padding(1.0).radius(15.0).clip_rounded(15.0).fill(t.surface)
        .border(1.0, if s.composer.focused { appearance::mix(t.accent, t.rule, 0.35) } else { t.rule })
        .on_focus_within_change(|s: &mut State, focused, _| s.composer.focused = focused)
        .on_drop_files(composer::drop_files).accepts_files({ let enabled = capturing || composer::can_attach(s); move |_| enabled })
        .on_drop_hover(|s: &mut State, over, _| s.composer.dragging = over);
    if s.composer.expanded { editor = editor.grow(1.0).min_h(0.0); }
    if let Some(draft) = draft {
        let draft_thread = thread.clone();
        let (search_matches, search_limited) = if s.composer.expanded && s.preferences.vim_enabled() {
            s.composer.vim_editor.as_ref().filter(|(key, _)| key == thread).map_or((vec![], false), |(_, editor)| editor.search_matches(&draft.text.text))
        } else { (vec![], false) };
        let match_count=search_matches.len();
        let editor_font=if s.composer.expanded{TextStyle::new(14.0,400.0).lh(26.6).mono()}else{TextStyle::new(15.0,500.0).lh(23.25)};
        let brackets = if s.composer.expanded && s.composer.focused {
            crate::editor_presentation::bracket_highlights(&draft.text)
        } else { vec![] };
        let suggestion=completion::suggest(s);
        let field = text_input(&draft.text, editor_font).key(format!("composer-{thread}")).label("Write a prompt · Ctrl+Enter sends · Ctrl+Shift+Enter queues")
            .text_highlights(search_matches.into_iter().enumerate().map(|(index, range)| rune::TextHighlight::new(range, appearance::mix(t.accent, t.surface, 0.22)).pad(0.0).vpad(0.0).radius(2.0).key(format!("vim-match-{index}"))).chain(brackets))
            .placeholder("Ask anything, / for commands and skills, or attach files…", t.subtle).color(t.text).w_full().px(if s.composer.expanded{16.0}else{19.0}).pt(if s.composer.expanded{20.0}else{18.0}).pb(if s.composer.expanded{20.0}else{4.0})
            .return_inserts_newline(true)
            .expanded(suggestion.is_some() || s.commands.open && s.commands.inline).controls(if suggestion.is_some(){"editor-tags"}else if s.commands.inline { "command-options" } else { "" })
            .active_descendant(if let Some(list)=&suggestion {list.active()} else if s.commands.inline { crate::command_picker::active_option(s) } else { String::new() })
            .on_input_paste_handler(rune::InputPasteHandler::new(composer::paste_image))
            .on_edit(move |s: &mut State| &mut s.composer.drafts.entry(draft_thread.clone()).or_default().text)
             .on_input_key(|s: &mut State, event: &rune::KeyEvent, tx| {
                if s.draft_key().and_then(|key| s.composer.drafts.get(key)).is_some_and(|draft| draft.text.is_composing()) { return false; }
                // Reveal hidden model bytes before modal navigation or destructive editing.
                if let Some(key)=s.draft_key().cloned() && let Some(d)=s.composer.drafts.get_mut(&key)
                    && d.text.has_replacements() { d.text.clear_replacements(); }
                 if input_key(s, event, tx) { return true; }
                 if s.composer.expanded && s.preferences.vim_enabled() && s.composer.vim_editor.as_ref().is_some_and(|(_, editor)| editor.command.is_some()) {
                     tx.focus("vim-command-line", true); return true;
                 }
                if event.key == rune::Key::Enter && event.mods.cmd { composer::send(s, tx, if event.mods.shift { "queue" } else { "send" }); return true; }
                let vim = s.composer.expanded && s.preferences.vim_enabled();
                let insert = s.composer.vim_editor.as_ref().is_some_and(|(_, editor)| editor.mode() == modalkit::env::vim::VimMode::Insert);
                if (!vim || insert && event.key != rune::Key::Escape) && crate::command_picker::inline_key(s, event, tx) { return true; }
                 if completion::key(s,event,tx){return true;}
                 if s.composer.expanded && let Some(key) = s.draft_key().cloned()
                     && let Some(draft) = s.composer.drafts.get_mut(&key) {
                     let pairs = &mut s.composer.editor_layout.pairs;
                     if !vim || s.composer.vim_editor.as_ref().is_some_and(|(k,e)| k == &key && e.label() == "INSERT") {
                         let macro_editor = s.composer.vim_editor.as_mut().filter(|(k,e)|
                             vim && *k == key && e.recording_pair(&draft.text));
                         if pairs.key(&key, &mut draft.text, event) {
                             if let Some((_,editor)) = macro_editor { editor.capture_pair(&draft.text); }
                             return true;
                         }
                     } else { pairs.clear(); }
                 }
                 let handled = vim_key(s, event);
                 if s.composer.vim_editor.as_ref().is_some_and(|(_, editor)| editor.command.is_some()) { tx.focus("vim-command-line", true); }
                 handled
            });
        editor = editor.child(if s.composer.expanded { crate::editor_presentation::expanded(s,&draft.text,field) }
            else { auto_grow(field, 2, 7).key("composer-grow").min_h(69.0).max_h(180.0) });
        if let Some(list)=suggestion {panel=panel.child(list.view(s));}
        if search_limited {
            editor = editor.child(text("Vim search highlighting reached its scan limit; search navigation is unchanged.").key("vim-search-paint-limit").role("status").font(font(10.0)).color(t.subtle).w_full().wrap());
        }
        if s.composer.expanded && s.preferences.vim_enabled()
            && let Some(command) = s.composer.vim_editor.as_ref().filter(|(key, _)| key == thread).and_then(|(_, editor)| editor.command.as_ref()) {
            let label = match command.prompt.as_str() { "/" => "Vim forward search", "?" => "Vim backward search", _ => "Vim Ex command" };
            let mut bar = row().key("vim-command-bar").w_full().px(19.0).gap(8.0).center_y().border(1.0, t.rule)
                .child(text(&command.prompt).font(font(13.0)).color(t.ink))
                .child(text_input(&command.text, font(13.0)).key("vim-command-line").label(label)
                    .placeholder("Enter applies · Escape cancels · ↑/↓ history", t.subtle).help("Up/Down recalls local history matching this line's text; Down restores your unfinished line. Recall never executes or sends.").color(t.text).grow(1.0).min_w(0.0).min_h(36.0).focus_ring(1.0, 0.0, t.ink)
                    .on_edit(|s: &mut State| &mut s.composer.vim_editor.as_mut().unwrap().1.command.as_mut().unwrap().text)
                    .on_input_key(|s: &mut State, event: &rune::KeyEvent, tx| {
                        use modalkit::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
                        if s.composer.vim_editor.as_ref().and_then(|(_, editor)| editor.command.as_ref()).is_some_and(|command| command.text.is_composing()) { return false; }
                         if input_key(s, event, tx) { return true; }
                         if !event.mods.cmd && !event.mods.ctrl && !event.mods.alt && !event.mods.shift && !event.mods.logo && matches!(event.key, rune::Key::Up | rune::Key::Down) {
                             if let Some((_, editor)) = s.composer.vim_editor.as_mut() { editor.command_history(event.key == rune::Key::Up); }
                             return true;
                         }
                        let code = match event.key { rune::Key::Enter => KeyCode::Enter, rune::Key::Escape => KeyCode::Esc, _ => return false };
                        let Some(thread) = s.draft_key().cloned() else { return true; };
                        if let Some((key, editor)) = s.composer.vim_editor.as_mut().filter(|(key, _)| key == &thread)
                            && let Some(draft) = s.composer.drafts.get_mut(key) {
                            editor.key(KeyEvent::new(code, KeyModifiers::NONE).into(), &mut draft.text);
                        }
                        tx.focus(format!("composer-{thread}"), true);
                        true
                    }));
            if matches!(command.prompt.as_str(),"/"|"?") && !command.text.text.is_empty() && !command.text.is_composing() {
                let title=format!("{match_count}{} {}",if search_limited {"+"} else {""},if match_count==1 {"match"}else{"matches"});
                bar=bar.child(text(title).key("vim-search-count").role("status").font(font(11.0)).color(t.muted));
            }
            editor=editor.child(bar);
        }
        if !draft.files.is_empty() || s.composer.pills.can_undo(thread) { editor = editor.child(crate::attachments::staged(s)); }
        if let Some(layer) = crate::attachments::pill_overlay(s) { panel = panel.child(layer); }
        if draft.files.iter().any(|file| file.audio_prompt) {
            editor = editor.child(text("Kimaki transcribes and runs this audio only when you Send/Queue. The recording and transcript are published to Discord.")
                .key("audio-prompt-notice").role("status").font(TextStyle::new(11.0,400.0).lh(17.6)).color(t.muted).w_full().px(14.0).pb(8.0).wrap());
        }
    }
    editor=editor.child(crate::audio_recording::view(s));
    if s.composer.screen.ready(thread) || s.composer.screen.blocks(thread) {
        let mut line=row().w_full().center_y().gap(8.0).px(14.0).child(text(if s.composer.screen.active(){"Processing screen prompt…".to_string()}else{format!("Screen recording · {} images · Local until sent",s.composer.screen.count())}).color(t.muted).wrap());
        if !s.composer.screen.active(){line=line.child(el().key("remove-screen").role("button").label("Remove recording").focusable(true).padding(6.0).child(text("Remove").color(t.ink)).on_press(|s:&mut State|s.composer.screen=Default::default()));}
        editor=editor.child(line);
    }
    let mut tools = row().key("composer-tools").w_full().padding(10.0).gap(if small{5.0}else{9.0}).center_y()
        .child(crate::composer_chrome::tool(s,"attach-files","Attach files",!capturing && !composer::can_attach(s),composer::attach));
    // In the compact editor let model labels shrink first so Stop and Queue
    // stay on the same line. Extra editor/upload controls may need a second row.
    if s.composer.expanded || s.composer.uploading { tools = tools.flex_wrap(); }
    if s.composer.uploading { tools = tools.child(text("Uploading…").role("status").font(font(11.0)).color(t.muted)); }
    if crate::model_picker::supported(s){tools=tools.child(crate::model_picker::toolbar(s));}
    // In Electron expanded controls trail the spacer; model controls stay left.
    tools=tools.child(el().grow(1.0).min_w(0.0));
    if s.composer.expanded {
        tools=tools.border_sides([1.0,0.0,0.0,0.0],t.rule);
        if s.preferences.vim_enabled() {
            let current = s.composer.vim_editor.as_ref().filter(|(key, _)| Some(key) == s.draft_key()).map(|(_, editor)| editor);
            if !small {
                let mode = draft.map_or("NORMAL", |d| crate::vim_editor::Editor::native_visual(current, &d.text).0);
                tools = tools.child(text(mode).key("vim-mode").role("status").label("Vim mode").font(font(10.0).tracking(0.6)).color(t.ink));
            }
            if let Some(recording) = current.and_then(|editor| editor.macro_indicator()) {
                tools = tools.child(text(recording).key("vim-macro-recording").role("status").font(font(10.0)).color(t.ink));
            }
            if let Some(status) = current.and_then(|editor| editor.status.as_ref()) {
                panel = panel.child(text(status).key("vim-status").role("status").font(font(10.0)).color(t.warning).w_full().wrap());
            }
        }
        tools = tools.child(el().key("toggle-vim").role("button").label(if s.preferences.vim_enabled() { "Vim on; turn Vim off" } else { "Vim off; turn Vim on" }).checked(s.preferences.vim_enabled()).focusable(true).min_h(34.0).px(8.0).center().radius(6.0).border(1.0,t.rule).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
            .child(text(if s.preferences.vim_enabled() { "Vim on" } else { "Vim off" }).font(font(11.0)).color(t.ink)).on_press(toggle_vim));
    }
    let working=crate::chat_header::working(s);
    let send_only=draft.and_then(|d|crate::command_picker::parse(&d.text.text,&s.commands.entries)).is_some_and(|(entry,_)|entry.kind=="skill"||entry.kind=="control");
    let queued=working&&!send_only;
    let pending=s.composer.outgoing.iter().any(|item|&item.thread==thread&&!item.terminal());
    tools=tools.child(crate::composer_chrome::tool(s,"toggle-composer",if s.composer.expanded{"Restore compact composer"}else{"Expand composer"},false,toggle));
    if working&&s.controls.supports("abort"){tools=tools.child(crate::composer_chrome::stop(s));}
    if crate::screen_prompt::available(){tools=tools.child(crate::composer_chrome::tool(s,"record-screen","Record screen · Ctrl+Shift+R",!crate::screen_prompt::enabled(s),crate::screen_prompt::start));}
    if !s.composer.screen.active()&&!s.composer.screen.ready(thread)&&s.controls.supports("audio-prompt")&&!s.composer.recording.pending()&&!draft.is_some_and(|d|d.files.iter().any(|file|file.audio_prompt)){
        tools=tools.child(crate::composer_chrome::tool(s,"record-audio","Record audio prompt",!crate::audio_recording::can_start(s),crate::audio_recording::start));
    }
    tools=tools.child(crate::composer_chrome::tool(s,"send-message",if pending{"Pending…"}else if queued{"Queue"}else{"Send"},blocked||empty||too_long||queued&&!s.controls.supports("queue"),move|s,tx|composer::send(s,tx,if queued{"queue"}else{"send"})));
    editor = editor.child(tools);
    if s.composer.dragging {
        editor = editor.child(col().key("file-drop-hint").absolute(0.0, 0.0).w_full().h_full().center().gap(8.0).radius(15.0).fill(t.surface).border(1.0, t.accent).a11y_hidden()
            .child(shell::icon(s, "Paperclip", 22.0, t.ink)).child(text("Drop files to attach").font(TextStyle::new(13.0, 500.0)).color(t.text))
            .child(text("Up to 10 files · 10 MiB each").font(font(11.0)).color(t.muted)));
    }
    // Keep rounded clipping on the editor; the border badge is an absolute sibling
    // inside an equally-sized wrapper so neither compact nor expanded geometry moves.
    let mut shell = col().key("composer-voice-shell").w_full().child(editor);
    if s.composer.expanded { shell = shell.grow(1.0).min_h(0.0); }
    if let Some(badge) = crate::voice_ui::badge(s, working) { shell = shell.child(badge); }
    panel = panel.child(shell);
    let hint = if !has_warning && s.composer.expanded && s.preferences.vim_enabled() && s.composer.vim_editor.as_ref().is_some_and(|(key, editor)| key == thread && editor.command.is_some()) {
        "Vim command line · Enter applies locally · Escape cancels · never sends"
    } else { "" };
    if !s.composer.expanded||working||!hint.is_empty(){panel=panel.child(crate::composer_chrome::footer(s,hint,working,blocked||empty||too_long));}
    panel.child(crate::composer_chrome::storage(s))
}
pub fn outgoing(s: &State) -> El {
    let Some(thread) = s.draft_key().filter(|_| !s.replay_mode) else { return el(); };
    let t = s.preferences.theme();
    let small = crate::responsive::small(s);
    let mut out = col().key("outgoing-messages").w_full().max_w(848.0).px(if small {20.0} else {24.0}).gap(36.0);
    for item in s.composer.outgoing.iter().filter(|o| &o.thread == thread).rev().take(5).collect::<Vec<_>>().into_iter().rev() {
        if crate::attachments::outgoing::published(item, &s.messages) { continue; }
        let state = match item.state.as_str() { "submitted" => if item.delivery == "queue" { "Queued" } else { "Sent" }, "failed" => "Couldn’t send", "unknown" => "Delivery uncertain", _ => "Sending…" };
        let mut body = col().grow(1.0).min_w(0.0).gap(14.0)
            .child(row().w_full().min_h(if small {26.0} else {32.0}).gap(10.0).center_y()
                .child(text("You").font(crate::transcript::author_font(s)).color(t.text))
                .child(text(state).key(format!("delivery-{}", item.id)).role("status").font(font(10.0)).color(if item.state == "failed" || item.state == "unknown" { t.danger } else { t.subtle })));
        if !item.text.is_empty() {
            body = body.child(col().w_full().max_h(240.0).scroll(ScrollSpec::default()).child(crate::rich_text::fragment(s, &format!("outgoing-{}", item.id), &item.text, false)));
        }
        body = crate::attachments::outgoing::append(s, item, body);
        if let Some(error) = &item.error { body = body.child(text(error.clone()).role("alert").font(font(11.0)).color(t.danger).w_full().wrap()); }
        if item.state == "failed" {
            let id = item.id.clone(); let can_restore = s.composer.drafts.get(thread).is_none_or(|d| d.text.text.is_empty() && d.files.is_empty());
            body = body.child(el().key(format!("restore-{id}")).role("button").label("Restore failed prompt (does not send)").help("Put this prompt back in an empty editor without resending it").focusable(true).min_h(30.0).px(8.0).radius(6.0).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
                .child(text("Restore prompt").font(font(11.0)).color(t.ink)).disabled(!can_restore).on_press(move |s: &mut State| composer::restore(s, &id)));
        }
        let prompt = Message { id: item.id.clone(), timestamp: String::new(), author: "You".into(), author_id: None, edited_at: None, body: "**ThreadDeck · local operator**".into(), bot: true, attachments: vec![], rich: Default::default() };
        out = out.child(row().key(format!("outgoing-{}", item.id)).role("article").label("Outgoing prompt").w_full().gap(if small {12.0} else {16.0}).pb(24.0)
            .child(crate::transcript::avatar(s, &prompt, crate::transcript::Expression::Ready)).child(body));
    }
    out
}

#[cfg(test)] mod tests {
    use super::*;
    use rune::{Env, Runtime, TextEdit};
    const THREAD: &str = "1580548865910898688";
    fn input_runtime(expanded: bool, vim: bool) -> Runtime<State> {
        let mut s = crate::initial();
        s.demo = false;
        s.replay_mode = false;
        s.thread = Some(THREAD.into());
        s.composer = composer::Composer::new(true);
        s.composer.expanded = expanded;
        s.preferences.vim = Some(vim);
        s.composer.drafts.insert(THREAD.into(), composer::Draft {
            text: TextEdit::new("one café tail"), ..Default::default()
        });
        let mut rt = Runtime::new(s, crate::ui::view, (960.0, 800.0), Env::new(true, 1.0));
        rt.on_key = Some(crate::shell::input_key);
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus(format!("composer-{THREAD}"), true));
        rt.frame(0.0);
        if expanded && vim { press(&mut rt, rune::Key::Text("i".into()), false); }
        rt.update(|s, _| s.composer.drafts.get_mut(THREAD).unwrap().text.set_selection(9, 4));
        rt.frame(0.0);
        rt
    }
    fn press(rt: &mut Runtime<State>, key: rune::Key, ctrl: bool) {
        rt.key(rune::KeyEvent { key, mods: rune::Mods { cmd: ctrl, ctrl, ..Default::default() } });
        rt.frame(0.0);
    }
    #[test] fn macro_replays_generated_pairs_and_literal_insert_keys_locally() {
        let mut rt = input_runtime(true, false);
        rt.update(|s,_| {
            s.preferences.vim = Some(true);
            let edit = &mut s.composer.drafts.get_mut(THREAD).unwrap().text;
            edit.replace_text("a\nb"); edit.set_caret(0);
        });
        for ch in "qaA(x)!\u{1b}qj@a".chars() {
            let key = if ch == '\u{1b}' { rune::Key::Escape } else { rune::Key::Text(ch.to_string()) };
            press(&mut rt, key, false);
        }
        assert_eq!(rt.state.composer.drafts[THREAD].text.text, "a(x)!\nb(x)!");
        assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn expanded_pairs_nest_skip_backspace_and_undo_in_both_editors() {
        for vim in [false,true] {
            let mut rt = input_runtime(true,false);
            rt.update(|s,_| {
                s.preferences.vim = Some(vim);
                s.composer.drafts.get_mut(THREAD).unwrap().text.replace_text("");
            });
            let type_keys = |rt: &mut Runtime<State>, keys: &str| {
                for c in keys.chars() { press(rt, rune::Key::Text(c.to_string()), false); }
            };
            if vim { type_keys(&mut rt,"i"); }
            type_keys(&mut rt,"([{");
            let edit = &rt.state.composer.drafts[THREAD].text;
            assert_eq!((&*edit.text, edit.focus), ("([{}])", 3));
            press(&mut rt, rune::Key::Backspace, false);
            assert_eq!(rt.state.composer.drafts[THREAD].text.text, "([])");
            type_keys(&mut rt,"\"尾\"])");
            let edit = &rt.state.composer.drafts[THREAD].text;
            assert_eq!((&*edit.text, edit.focus), ("([\"尾\"])", 9));
            if vim {
                press(&mut rt, rune::Key::Escape, false);
                type_keys(&mut rt,"u");
                assert_eq!(rt.state.composer.drafts[THREAD].text.text, "");
            }
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test] fn expanded_pairs_wrap_reverse_unicode_selection_and_undo() {
        for vim in [false,true] {
            let mut rt = input_runtime(true,vim);
            press(&mut rt, rune::Key::Text("[".into()), false);
            let edit = &rt.state.composer.drafts[THREAD].text;
            assert_eq!((&*edit.text, edit.anchor, edit.focus), ("one [café] tail",10,5));
            press(&mut rt, rune::Key::Command('z'), true);
            assert_eq!(rt.state.composer.drafts[THREAD].text.text, "one café tail");
        }
    }
    #[test] fn expanded_pairs_respect_literal_input_ime_clipboard_and_mode() {
        for (expanded, vim, initial, at, key, expected) in [
            (false, false, "", 0, "(", "("),
            (true, false, "word", 0, "(", "(word"),
            (true, false, "don", 3, "'", "don'"),
            (true, false, "尾", 0, "\"", "\"尾"),
            (true, false, "", 0, "'", "''"),
            (true, false, ";", 0, "[", "[];"),
            (true, false, ")", 0, ")", "))"),
            (true, false, "", 0, "`", "`"),
            (true, false, "", 0, "<", "<"),
            (true, true, "one", 0, "(", "one"),
        ] {
            let mut rt = input_runtime(expanded,false);
            rt.update(|s,_| {
                s.preferences.vim = Some(vim);
                let edit = &mut s.composer.drafts.get_mut(THREAD).unwrap().text;
                edit.replace_text(initial);
                edit.set_caret(at);
            });
            press(&mut rt, rune::Key::Text(key.into()), false);
            assert_eq!(rt.state.composer.drafts[THREAD].text.text, expected);
        }
        let mut rt = input_runtime(true,false);
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        board.set_text("(");
        rt.update(|_, tx| tx.request_paste());
        rt.frame(0.0);
        rt.ime(rune::Ime::Preedit("[".into(), Some((0,1)), vec![]));
        rt.frame(0.0);
        rt.ime(rune::Ime::Commit("[".into()));
        rt.frame(0.0);
        assert_eq!(rt.state.composer.drafts[THREAD].text.text, "one ([ tail");
    }
    #[test] fn wrapped_screen_keys_follow_the_drawn_rows_and_keep_logical_j() {
        let mut rt = input_runtime(true, false);
        for &font in crate::typography::FONTS { rt.add_font(font); }
        let (ui, mono) = crate::typography::FAMILIES;
        rt.set_font_families(ui, mono);
        rt.set_system_reduced_motion(true);
        let sample = format!("{}\nEND", "alpha beta gamma ".repeat(18));
        rt.update(|s, _| {
            s.preferences.vim = Some(true);
            let edit = &mut s.composer.drafts.get_mut(THREAD).unwrap().text;
            edit.replace_text(&sample);
            edit.set_caret(0);
        });
        rt.frame(0.6);
        let keys = |rt: &mut Runtime<State>, sequence: &str| {
            for ch in sequence.chars() { press(rt, rune::Key::Text(ch.to_string()), false); }
            rt.state.composer.drafts[THREAD].text.focus
        };
        let [x,y,_,_] = rt.presented("vim-cursor-block").unwrap().0;
        let second = keys(&mut rt, "gj");
        assert!(second > 0 && second < 306, "gj reached {second}");
        let [left,top,_,_] = rt.presented("vim-cursor-block").unwrap().0;
        assert!((left-x).abs() < 1.0 && (top-y-26.6).abs() < 1.0);
        assert_eq!(keys(&mut rt,"gk"),0);
        assert_eq!(keys(&mut rt,"g$"),second-1);
        assert_eq!(keys(&mut rt,"g0"),0);
        assert_eq!(keys(&mut rt,"llgj"),second+2);
        assert_eq!(keys(&mut rt,"g0"),second);
        assert!(keys(&mut rt,"gg02gj") > second);
        assert_eq!(keys(&mut rt,"2gk"),0);
        keys(&mut rt,"vgj");
        assert_eq!(rt.state.composer.drafts[THREAD].text.selected(), &sample[..second+1]);
        press(&mut rt, rune::Key::Escape, false);
        assert_eq!(keys(&mut rt,"0dgj"),0);
        assert_eq!(rt.state.composer.drafts[THREAD].text.text, sample[second..]);
        assert_eq!(keys(&mut rt,"ugg0j"),307);
        assert_eq!(rt.state.composer.drafts[THREAD].text.text, sample);
        rt.set_viewport((480.0,800.0),1.0);
        rt.frame(0.6);
        let narrow = keys(&mut rt,"gg0gj");
        assert!(narrow > 0 && narrow < second);
        assert_eq!(keys(&mut rt,"gkg$"),narrow-1);
        rt.update(|s,_| {
            let edit = &mut s.composer.drafts.get_mut(THREAD).unwrap().text;
            edit.replace_text("  café尾\n\n🦉嗯\n");
            edit.set_caret(0);
        });
        rt.frame(0.016);
        assert_eq!(keys(&mut rt,"g^"),2);
        assert_eq!(keys(&mut rt,"g$"),7);
        assert_eq!(keys(&mut rt,"gj"),11);
        assert_eq!(keys(&mut rt,"gj"),12);
        assert_eq!(keys(&mut rt,"g$"),16);
        assert_eq!(keys(&mut rt,"gj"),20);
        assert_eq!(keys(&mut rt,"gk"),12);
        assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn native_visual_drag_keeps_capture_across_frames_and_deletes_the_word() {
        for reverse in [false, true] {
            let mut rt = input_runtime(true, false);
            for &font in crate::typography::FONTS { rt.add_font(font); }
            let (ui, mono) = crate::typography::FAMILIES;
            rt.set_font_families(ui, mono);
            rt.set_system_reduced_motion(true);
            rt.update(|s, _| {
                s.preferences.vim = Some(true);
                let edit = &mut s.composer.drafts.get_mut(THREAD).unwrap().text;
                edit.replace_text("one two three");
                edit.set_caret(0);
            });
            rt.frame(0.6);
            let [x,y,w,h] = rt.presented("vim-cursor-block").unwrap().0;
            let (a,b) = if reverse { (7,4) } else { (4,7) };
            let y = y + h / 2.0;
            let start = x + w * a as f32;
            let end = x + w * b as f32;
            rt.pointer_move(start,y);
            rt.pointer_down(start,y);
            for step in 1..=6 {
                rt.pointer_move(start + (end-start)*step as f32/6.0,y);
                rt.frame(0.016);
            }
            rt.pointer_up(end,y);
            rt.frame(0.016);
            let edit = &rt.state.composer.drafts[THREAD].text;
            assert_eq!((edit.anchor,edit.focus), (a,b));
            assert_eq!(crate::vim_editor::Editor::native_visual(None, edit), ("VISUAL", if reverse {4} else {6}));
            press(&mut rt, rune::Key::Text("x".into()), false);
            assert_eq!(rt.state.composer.drafts[THREAD].text.text, "one  three");
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test] fn clipboard_replaces_only_selected_text_in_all_editors() {
        for (expanded, vim) in [(false, false), (true, false), (true, true)] {
            let mut rt = input_runtime(expanded, vim);
            let board = rune::clipboard::memory();
            rt.use_clipboard(&board);
            press(&mut rt, rune::Key::Command('c'), true);
            assert_eq!(board.text().unwrap().as_str(), "café");
            press(&mut rt, rune::Key::Command('x'), true);
            assert_eq!(rt.state.composer.drafts[THREAD].text.text, "one  tail");
            board.set_text("日本語\n🦉");
            // Request the native field paste directly: the headless runtime
            // has no OS event loop to service queued Ctrl+V reads.
            rt.update(|_, tx| tx.request_paste());
            rt.frame(0.0);
            assert_eq!(rt.state.composer.drafts[THREAD].text.text, "one 日本語\n🦉 tail");
            press(&mut rt, rune::Key::Command('a'), true);
            press(&mut rt, rune::Key::Command('c'), true);
            assert_eq!(board.text().unwrap().as_str(), "one 日本語\n🦉 tail");
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test] fn ime_composition_owns_shortcuts_and_commits_once_over_selection() {
        for (expanded, vim) in [(false, false), (true, false), (true, true)] {
            let mut rt = input_runtime(expanded, vim);
            rt.ime(rune::Ime::Preedit("nihon".into(), Some((0, 5)), vec![]));
            rt.frame(0.0);
            press(&mut rt, rune::Key::Enter, true);
            assert!(rt.state.composer.error.is_none());
            press(&mut rt, rune::Key::Command('k'), true);
            press(&mut rt, rune::Key::Tab, true);
            press(&mut rt, rune::Key::Command('p'), true);
            assert!(!rt.state.finder.active, "search stole IME focus");
            assert!(rt.state.composer.editor_prefix.is_none());
            let edit = &rt.state.composer.drafts[THREAD].text;
            assert!(edit.is_composing());
            assert_eq!(edit.text, "one café tail");
            rt.ime(rune::Ime::Commit("日本".into()));
            rt.frame(0.0);
            press(&mut rt, rune::Key::Text("!".into()), false);
            assert_eq!(rt.state.composer.drafts[THREAD].text.text, "one 日本! tail");
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test] fn escape_leaves_plain_editor_but_stays_in_vim() {
        for (expanded, vim) in [(false, false), (true, false), (true, true)] {
            let mut rt = input_runtime(expanded, vim);
            press(&mut rt, rune::Key::Escape, false);
            let edit = &rt.state.composer.drafts[THREAD].text;
            assert_eq!(edit.focused, vim);
            assert_eq!(edit.text, "one café tail");
            assert_eq!(rt.state.composer.expanded, expanded);
        }
    }
    #[test] fn insert_native_selection_replacement_stays_in_the_native_field() {
        let mut state = crate::initial(); state.demo = false; state.replay_mode = false;
        state.composer = composer::Composer::new(true); state.composer.expanded = true;
        state.preferences.vim = Some(true); state.thread = Some("1580548865910898688".into());
        let thread = state.thread.clone().unwrap();
        state.composer.drafts.insert(thread.clone(), composer::Draft { text: TextEdit::new("one café tail"), ..Default::default() });
        let key = |key| rune::KeyEvent { key, mods: Default::default() };
        assert!(vim_key(&mut state, &key(rune::Key::Text("i".into()))));
        state.composer.drafts.get_mut(&thread).unwrap().text.set_selection(4, 9);
        assert!(!vim_key(&mut state, &key(rune::Key::Text("尾".into()))));
        state.composer.drafts.get_mut(&thread).unwrap().text.insert("尾");
        assert!(vim_key(&mut state, &key(rune::Key::Text("!".into()))));
        assert_eq!(state.composer.drafts[&thread].text.text, "one 尾! tail");
        assert!(vim_key(&mut state, &key(rune::Key::Escape)));
        assert!(vim_key(&mut state, &key(rune::Key::Text("u".into()))));
        assert_eq!(state.composer.drafts[&thread].text.text, "one café tail");
    }
    #[test] fn selected_insert_edits_and_shift_navigation_are_native_but_escape_is_modal() {
        for mode in ["i", "R"] {
            let mut state = crate::initial(); state.demo = false; state.replay_mode = false;
            state.composer = composer::Composer::new(true); state.composer.expanded = true;
            state.preferences.vim = Some(true); state.thread = Some("1580548865910898688".into());
            let thread = state.thread.clone().unwrap();
            state.composer.drafts.insert(thread.clone(), composer::Draft { text: TextEdit::new("café\n尾 tail"), ..Default::default() });
            let key = |key| rune::KeyEvent { key, mods: Default::default() };
            assert!(vim_key(&mut state, &key(rune::Key::Text(mode.into()))));
            state.composer.drafts.get_mut(&thread).unwrap().text.set_selection(9, 0);
            for event in [rune::Key::Backspace, rune::Key::Delete, rune::Key::Enter, rune::Key::Left, rune::Key::Right, rune::Key::Home, rune::Key::End] {
                assert!(!vim_key(&mut state, &key(event)));
                assert_eq!(state.composer.drafts[&thread].text.text, "café\n尾 tail");
            }
            assert!(vim_key(&mut state, &key(rune::Key::Escape)));
            assert_eq!(state.composer.drafts[&thread].text.text, "café\n尾 tail");
            assert_eq!(state.composer.drafts[&thread].text.selected_all(), "");
            assert!(vim_key(&mut state, &key(rune::Key::Text("i".into()))));
            let shifted = rune::KeyEvent { key: rune::Key::Right, mods: rune::Mods { shift: true, ..Default::default() } };
            assert!(!vim_key(&mut state, &shifted));
        }
    }
    #[test] fn committed_search_paints_real_input_glyphs_in_both_themes() {
        use modalkit::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        for dark in [false, true] {
            let mut state = crate::initial(); state.demo = false; state.replay_mode = false;
            state.composer = composer::Composer::new(true); state.composer.expanded = true;
            state.preferences.vim = Some(true); state.preferences.mode = if dark { appearance::Mode::Dark } else { appearance::Mode::Light };
            state.thread = Some("1580548865910898688".into());
            let thread = state.thread.clone().unwrap();
            let mut edit = TextEdit::new("café first\ncafé last"); edit.set_caret(0);
            let mut editor = crate::vim_editor::Editor::new(&edit);
            editor.key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE).into(), &mut edit);
            editor.command.as_mut().unwrap().text.insert("caf.");
            editor.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE).into(), &mut edit);
            let carets = edit.carets();
            state.composer.drafts.insert(thread.clone(), composer::Draft { text: edit, ..Default::default() });
            state.composer.vim_editor = Some((thread.clone(), editor));
            let mut rt = Runtime::new(state, |s, _| col().w_full().h_full().child(view(s)), (1000.0, 800.0), Env::new(dark, 1.0));
            rt.set_system_reduced_motion(true); rt.frame(0.0);
            let matches: Vec<_> = rt.elements().into_iter().filter(|element| element.key.as_deref().is_some_and(|key| key.starts_with("vim-match-"))).collect();
            assert_eq!(matches.len(), 2);
            assert!(matches.iter().all(|element| element.rect[2] > 0.0 && element.rect[3] > 0.0));
            assert_eq!(rt.state.composer.drafts[&thread].text.carets(), carets);
        }
    }
    fn height(prompt: &str) -> f32 {
        let mut state = crate::initial(); state.demo = false; state.replay_mode = false;
        state.composer = composer::Composer::new(true); state.thread = Some("1580548865910898688".into());
        state.composer.drafts.insert(state.thread.clone().unwrap(), composer::Draft { text: TextEdit::new(prompt), ..Default::default() });
        let mut rt = Runtime::new(state, |s, _| col().w_full().h_full().child(view(s)), (1000.0, 800.0), Env::new(true, 1.0));
        rt.set_system_reduced_motion(true); rt.frame(0.0);
        rt.presented("composer-grow").unwrap().0[3]
    }
    #[test] fn compact_editor_grows_then_scrolls_instead_of_filling_the_window() {
        let short = height("Hello"); let medium = height("One\nTwo\nThree\nFour"); let long = height(&"More\n".repeat(50));
        assert!(short >= 62.0 && short < medium, "short={short}, medium={medium}");
        assert!(long <= 180.0 && long >= medium, "long={long}, medium={medium}");
    }
    #[test]fn expanded_editor_matches_heading_metrics_and_preserves_draft_selection_when_restored(){
        let mut state=crate::initial();state.demo=false;state.replay_mode=false;state.composer=composer::Composer::new(true);state.preferences.vim=Some(true);
        let id="1580548865910898688";state.thread=Some(id.into());state.composer.expanded=true;
        let mut edit=TextEdit::new("café\nRetain this selection");edit.set_selection(0,5);let carets=edit.carets();
        state.composer.drafts.insert(id.into(),composer::Draft{text:edit,..Default::default()});
        let mut rt=Runtime::new(state,|s,_|col().w_full().h_full().child(view(s)),(1000.0,800.0),Env::new(true,1.0));rt.frame(0.0);
        let header=rt.presented("expanded-editor-heading").unwrap().0;let back=rt.presented("restore-compact-composer").unwrap().0;
        assert!(header[3]>=62.0&&header[3]<65.0,"{header:?}");assert!(back[0]>500.0,"Back to chat is right-aligned");
        let elements=rt.elements();let input=elements.iter().find(|e|e.key.as_deref()==Some("composer-1580548865910898688")).unwrap();
        assert_eq!(input.text_style.as_ref().unwrap().size,14.0);assert_eq!(input.text_style.as_ref().unwrap().line_height,26.6);
        assert!(rt.presented("toggle-vim").unwrap().0[0]>500.0);
        rt.update(toggle);rt.frame(0.0);assert!(!rt.state.composer.expanded);assert_eq!(rt.state.composer.drafts[id].text.carets(),carets);
        rt.update(toggle);rt.frame(0.0);assert_eq!(rt.state.composer.drafts[id].text.text,"café\nRetain this selection");assert_eq!(rt.state.composer.drafts[id].text.carets(),carets);assert!(rt.state.composer.outgoing.is_empty());
    }
}
