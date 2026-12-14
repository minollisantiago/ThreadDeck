//! Compact prompt editor. Delivery rules live in composer.rs, never in visuals.
use crate::{State, appearance, client::Message, composer, shell};
use rune::{El, ScrollSpec, TextStyle, Tx, auto_grow, col, el, row, text, text_input};
fn font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.8) }
pub fn toggle(s: &mut State, tx: &mut Tx) {
    if s.draft_key().is_none() || s.demo || s.replay_mode { return; }
    s.composer.editor_prefix = None;
    s.composer.expanded = !s.composer.expanded;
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
    let p = matches!(&event.key, rune::Key::Text(value) if value.eq_ignore_ascii_case("p")) || matches!(event.key, rune::Key::Command('p'));
    if event.mods.cmd && !event.mods.shift && p { s.composer.editor_prefix = Some(std::time::Instant::now()); return true; }
    if let Some(at) = s.composer.editor_prefix.take() {
        if !event.mods.alt && p && at.elapsed() < std::time::Duration::from_secs(2) { toggle(s, tx); return true; }
    }
    false
}
fn icon_button(s: &State, key: &str, label: &str, icon: &str, active: bool, action: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    el().key(key).role("button").label(label).help(label).focusable(true).size(34.0, 34.0).center().radius(8.0)
        .fill(if active { appearance::mix(t.accent, t.surface, 0.14) } else { t.surface }).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
        .child(shell::icon(s, icon, if icon == "Paperclip" { 17.0 } else { 14.0 }, if active { t.ink } else { t.muted })).on_press(action)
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
        Ok(()) => { s.composer.vim_editor = None; },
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
    let empty = draft.is_none_or(|d| d.text.text.trim().is_empty() && d.files.is_empty());
    let count = draft.map_or(0, |d| d.text.text.encode_utf16().count());
    let too_long = count > 50_000;
    let mut panel = col().key("composer-panel").role("region").label("Prompt composer").w_full().max_w(930.0).px(34.0).pb(14.0)
        .on_hover_change(|s:&mut State,inside,_|s.shell.composer_hovered=inside);
    if s.composer.expanded {
        panel = panel.max_w(f32::MAX).grow(1.0).min_h(0.0).h_full().label("Expanded prompt editor")
            .child(el().key("restore-compact-composer").role("button").label("Back to chat").focusable(true).min_h(36.0).focus_ring(2.0, 2.0, t.ink)
                .child(text("Back to chat · Ctrl P, P").font(font(11.0)).color(t.ink)).on_press(toggle));
    }
    if let Some(error) = &s.composer.error { panel = panel.child(text(error.clone()).role("alert").font(font(11.0)).color(t.danger).w_full().wrap()); }
    if let Some(status) = &s.composer.recording.status {
        panel = panel.child(text(status.clone()).key("recording-status").role("status").font(font(11.0)).color(t.muted).w_full().wrap());
    }
    if s.composer.recording.pending() {
        let mut controls = row().key("recording-controls").gap(8.0).center_y();
        if s.composer.recording.retained.is_some() {
            controls = controls.child(icon_button(s, "preview-recording", "Preview retained recording", "Play", false, crate::audio_recording::preview))
                .child(el().key("retry-recording").role("button").label("Retry recording attachment").focusable(true).min_h(34.0).px(8.0).radius(6.0).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
                    .child(text("Retry attachment").font(font(11.0)).color(t.ink)).disabled(!crate::audio_recording::can_retry(s)).on_press(crate::audio_recording::retry));
        }
        panel = panel.child(controls.child(icon_button(s, "discard-recording", "Discard local recording", "Trash2", false, crate::audio_recording::discard).disabled(s.composer.recording.uploading)));
    }
    panel = panel.child(crate::session_controls::connection(s));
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
    if s.models.open {panel=panel.child(crate::model_picker::modal(s));}
    let mut editor = col().key("composer-box").w_full().padding(1.0).radius(15.0).clip_rounded(15.0).fill(t.surface)
        .border(1.0, if s.composer.focused { appearance::mix(t.accent, t.rule, 0.35) } else { t.rule })
        .on_focus_within_change(|s: &mut State, focused, _| s.composer.focused = focused)
        .on_drop_files(composer::drop_files).accepts_files({ let enabled = composer::can_attach(s); move |_| enabled })
        .on_drop_hover(|s: &mut State, over, _| s.composer.dragging = over);
    if s.composer.expanded { editor = editor.grow(1.0).min_h(0.0); }
    if crate::chat_header::working(s) {
        editor = editor.child(text("● ● ●  Agent is working…").key("composer-activity").role("status").font(font(10.0)).color(t.ink).px(19.0).pt(14.0));
    }
    if let Some(draft) = draft {
        let draft_thread = thread.clone();
        let (search_matches, search_limited) = if s.composer.expanded && s.preferences.vim_enabled() {
            s.composer.vim_editor.as_ref().filter(|(key, _)| key == thread).map_or((vec![], false), |(_, editor)| editor.search_matches(&draft.text.text))
        } else { (vec![], false) };
        let field = text_input(&draft.text, font(13.0)).key(format!("composer-{thread}")).label("Write a prompt · Ctrl+Enter sends · Ctrl+Shift+Enter queues")
            .text_highlights(search_matches.into_iter().enumerate().map(|(index, range)| rune::TextHighlight::new(range, appearance::mix(t.accent, t.surface, 0.22)).pad(0.0).vpad(0.0).radius(2.0).key(format!("vim-match-{index}"))))
            .placeholder("Ask anything, / for commands and skills, or attach files…", t.subtle).color(t.text).w_full().px(19.0).pt(18.0).pb(4.0)
            .return_inserts_newline(true)
            .expanded(s.commands.open && s.commands.inline).controls(if s.commands.inline { "command-options" } else { "" })
            .active_descendant(if s.commands.inline { crate::command_picker::active_option(s) } else { String::new() })
            .on_input_paste_handler(rune::InputPasteHandler::new(composer::paste_image))
            .on_edit(move |s: &mut State| &mut s.composer.drafts.entry(draft_thread.clone()).or_default().text)
             .on_input_key(|s: &mut State, event: &rune::KeyEvent, tx| {
                if s.draft_key().and_then(|key| s.composer.drafts.get(key)).is_some_and(|draft| draft.text.is_composing()) { return false; }
                 if input_key(s, event, tx) { return true; }
                 if s.composer.expanded && s.preferences.vim_enabled() && s.composer.vim_editor.as_ref().is_some_and(|(_, editor)| editor.command.is_some()) {
                     tx.focus("vim-command-line", true); return true;
                 }
                if event.key == rune::Key::Enter && event.mods.cmd { composer::send(s, if event.mods.shift { "queue" } else { "send" }); return true; }
                let vim = s.composer.expanded && s.preferences.vim_enabled();
                let insert = s.composer.vim_editor.as_ref().is_some_and(|(_, editor)| editor.mode() == modalkit::env::vim::VimMode::Insert);
                if (!vim || insert && event.key != rune::Key::Escape) && crate::command_picker::inline_key(s, event, tx) { return true; }
                 let handled = vim_key(s, event);
                 if s.composer.vim_editor.as_ref().is_some_and(|(_, editor)| editor.command.is_some()) { tx.focus("vim-command-line", true); }
                 handled
            });
        editor = editor.child(if s.composer.expanded { auto_grow(field, 1, 100_000).key("composer-grow").grow(1.0).min_h(0.0).max_h(f32::MAX) }
            else { auto_grow(field, 2, 7).key("composer-grow").min_h(69.0).max_h(180.0) });
        if search_limited {
            editor = editor.child(text("Vim search painting is limited to 4096 matches and drafts up to 1 MiB; search navigation is unchanged.").key("vim-search-paint-limit").role("status").font(font(10.0)).color(t.subtle).w_full().wrap());
        }
        if s.composer.expanded && s.preferences.vim_enabled()
            && let Some(command) = s.composer.vim_editor.as_ref().filter(|(key, _)| key == thread).and_then(|(_, editor)| editor.command.as_ref()) {
            let label = match command.prompt.as_str() { "/" => "Vim forward search", "?" => "Vim backward search", _ => "Vim Ex command" };
            editor = editor.child(row().key("vim-command-bar").w_full().px(19.0).gap(8.0).center_y().border(1.0, t.rule)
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
                    })));
        }
        let mut files = col().w_full().px(19.0).gap(8.0).max_h(140.0).scroll(ScrollSpec::default());
        for file in &draft.files {
            let id = file.id.clone(); let thread = thread.clone();
            let mut item = row().w_full().padding(10.0).gap(10.0).center_y().radius(9.0).border(1.0, t.rule)
                .child(shell::icon(s, "Paperclip", 14.0, t.ink))
                .child(text(format!("{}{}", file.name, if file.available { "" } else { " · reattach after restart" })).font(font(11.0)).color(t.text).grow(1.0).min_w(0.0).truncate().help_when_truncated(file.name.clone()));
            if file.audio_prompt || (s.controls.supports("audio-prompt") && crate::audio_prompt::supported(&file.name)) {
                let id = id.clone();
                item = item.child(el().key(format!("audio-prompt-{id}")).role("checkbox").label(format!("Audio prompt: {}", file.name)).checked(file.audio_prompt)
                    .help("When selected, Send/Queue asks Kimaki to transcribe and run this audio. Only one audio prompt is allowed.").focusable(true).min_h(34.0).px(8.0).radius(6.0).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
                    .child(text(if file.audio_prompt { "✓ Audio prompt" } else { "Audio prompt" }).font(font(11.0)).color(if file.audio_prompt { t.ink } else { t.muted }))
                    .disabled(s.composer.blocked(&thread) || s.composer_stale() || draft_problem)
                    .on_press(move |s: &mut State| crate::audio_prompt::toggle(s, &id)));
            }
            files = files.child(item
                .child(icon_button(s, &format!("remove-{id}"), &format!("Remove attachment: {}", file.name), "X", false, move |s, _| {
                    if crate::upload_refs::removed(s, &id) { s.composer.drafts.entry(thread.clone()).or_default().files.retain(|f| f.id != id); }
                }).disabled(s.composer.uploading)));
        }
        if !draft.files.is_empty() { editor = editor.child(files); }
        if draft.files.iter().any(|file| file.audio_prompt) {
            editor = editor.child(text("Kimaki transcribes and runs this audio only when you Send/Queue. The recording and transcript are published to Discord.")
                .key("audio-prompt-notice").role("status").font(font(10.0)).color(t.muted).w_full().px(19.0).wrap());
        }
    }
    let mut tools = row().key("composer-tools").w_full().padding(10.0).gap(9.0).center_y()
        .child(crate::composer_chrome::tool(s,"attach-files","Attach files",!composer::can_attach(s),composer::attach));
    if s.composer.uploading { tools = tools.child(text("Uploading…").role("status").font(font(11.0)).color(t.muted)); }
    if s.thread.is_some()&&s.controls.supports("model-controls"){tools=tools.child(crate::model_picker::toolbar(s));}
    if s.composer.expanded {
        if s.preferences.vim_enabled() {
            let current = s.composer.vim_editor.as_ref().filter(|(key, _)| Some(key) == s.draft_key()).map(|(_, editor)| editor);
            tools = tools.child(text(current.map_or("NORMAL", |editor| editor.label())).key("vim-mode").role("status").label("Vim mode").font(font(10.0)).color(t.ink));
            if let Some(status) = current.and_then(|editor| editor.status.as_ref()) {
                panel = panel.child(text(status).key("vim-status").role("status").font(font(10.0)).color(t.warning).w_full().wrap());
            }
        }
        tools = tools.child(el().key("toggle-vim").role("button").label(if s.preferences.vim_enabled() { "Vim on; turn Vim off" } else { "Vim off; turn Vim on" }).checked(s.preferences.vim_enabled()).focusable(true).min_h(34.0).px(8.0).radius(6.0).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
            .child(text(if s.preferences.vim_enabled() { "Vim on" } else { "Vim off" }).font(font(11.0)).color(t.ink)).on_press(toggle_vim));
    }
    let working=crate::chat_header::working(s);
    let send_only=draft.and_then(|d|crate::command_picker::parse(&d.text.text,&s.commands.entries)).is_some_and(|(entry,_)|entry.kind=="skill"||entry.kind=="control");
    let queued=working&&!send_only;
    let pending=s.composer.outgoing.iter().any(|item|&item.thread==thread&&!item.terminal());
    tools=tools.child(el().grow(1.0).min_w(0.0))
        .child(crate::composer_chrome::tool(s,"toggle-composer",if s.composer.expanded{"Restore compact composer"}else{"Expand composer"},false,toggle));
    if working&&s.controls.supports("abort"){tools=tools.child(crate::composer_chrome::stop(s));}
    if s.controls.supports("audio-prompt")&&!s.composer.recording.pending()&&!draft.is_some_and(|d|d.files.iter().any(|file|file.audio_prompt)){
        tools=tools.child(crate::composer_chrome::tool(s,"record-audio","Record audio prompt",!crate::audio_recording::can_start(s),crate::audio_recording::start));
    }
    tools=tools.child(crate::composer_chrome::tool(s,"send-message",if pending{"Pending…"}else if queued{"Queue"}else{"Send"},blocked||empty||too_long||queued&&!s.controls.supports("queue"),move|s,_|composer::send(s,if queued{"queue"}else{"send"})));
    editor = editor.child(tools);
    if s.composer.dragging {
        editor = editor.child(col().key("file-drop-hint").absolute(0.0, 0.0).w_full().h_full().center().gap(8.0).radius(15.0).fill(t.surface).border(1.0, t.accent).a11y_hidden()
            .child(shell::icon(s, "Paperclip", 22.0, t.ink)).child(text("Drop files to attach").font(TextStyle::new(13.0, 500.0)).color(t.text))
            .child(text("Up to 10 files · 10 MiB each").font(font(11.0)).color(t.muted)));
    }
    panel = panel.child(editor);
    if let Some(error) = &s.upload_refs.error { panel = panel.child(text(error).key("upload-protection-error").role("alert").font(font(11.0)).color(t.danger).w_full().wrap()); }
    let feedback = if draft_problem { "Resolve the saved-draft conflict/error before sending".into() }
        else if draft.is_some_and(|d| d.files.iter().any(|f| !f.available)) { "Reattach restored files before sending".into() }
        else if s.composer_stale() { "Backend data unavailable or stale · reconnect before sending".into() }
        else if let Some(problem) = audio_problem { problem }
        else if blocked { "Delivery/upload pending · do not resend".into() }
        else if too_long { format!("{count} / 50,000 characters · over limit") }
        else if s.composer.expanded && s.preferences.vim_enabled() && s.composer.vim_editor.as_ref().is_some_and(|(key, editor)| key == thread && editor.command.is_some()) { "Vim command line · Enter applies locally · Escape cancels · never sends".into() }
        else { String::new() };
    if !s.composer.expanded||working||!feedback.is_empty(){panel=panel.child(crate::composer_chrome::footer(s,&feedback,working,blocked||empty||too_long));}
    panel.child(crate::composer_chrome::storage(s))
}
pub fn outgoing(s: &State) -> El {
    let Some(thread) = s.draft_key().filter(|_| !s.replay_mode) else { return el(); };
    let t = s.preferences.theme();
    let mut out = col().key("outgoing-messages").w_full().max_w(848.0).px(24.0).gap(36.0);
    for item in s.composer.outgoing.iter().filter(|o| &o.thread == thread).rev().take(5).collect::<Vec<_>>().into_iter().rev() {
        if item.state == "submitted" && !item.message_ids.is_empty() && item.message_ids.iter().all(|id| s.messages.iter().any(|m| &m.id == id)) { continue; }
        let state = match item.state.as_str() { "submitted" => if item.delivery == "queue" { "Queued" } else { "Sent" }, "failed" => "Couldn’t send", "unknown" => "Delivery uncertain", _ => "Sending…" };
        let mut body = col().grow(1.0).min_w(0.0).gap(14.0)
            .child(row().w_full().min_h(32.0).gap(10.0).center_y()
                .child(text("You").font(TextStyle::new(12.0, 500.0)).color(t.text))
                .child(text(format!("{state} · {}", item.state)).key(format!("delivery-{}", item.id)).role("status").font(font(10.0)).color(if item.state == "failed" || item.state == "unknown" { t.danger } else { t.subtle })))
            .child(col().w_full().max_h(240.0).scroll(ScrollSpec::default()).child(crate::rich_text::fragment(s, &format!("outgoing-{}", item.id), &item.text, false)));
        for file in &item.files { body = body.child(text(format!("{}: {}", if file.audio_prompt { "Audio prompt" } else { "Attached" }, file.name)).font(font(11.0)).color(t.muted).w_full().wrap()); }
        if let Some(error) = &item.error { body = body.child(text(error.clone()).role("alert").font(font(11.0)).color(t.danger).w_full().wrap()); }
        if item.state == "failed" {
            let id = item.id.clone(); let can_restore = s.composer.drafts.get(thread).is_none_or(|d| d.text.text.is_empty() && d.files.is_empty());
            body = body.child(el().key(format!("restore-{id}")).role("button").label("Restore failed prompt (does not send)").help("Put this prompt back in an empty editor without resending it").focusable(true).min_h(30.0).px(8.0).radius(6.0).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
                .child(text("Restore prompt").font(font(11.0)).color(t.ink)).disabled(!can_restore).on_press(move |s: &mut State| composer::restore(s, &id)));
        }
        let prompt = Message { id: item.id.clone(), timestamp: String::new(), author: "You".into(), author_id: None, edited_at: None, body: "**ThreadDeck · local operator**".into(), bot: true, attachments: vec![], rich: Default::default() };
        out = out.child(row().key(format!("outgoing-{}", item.id)).role("article").label("Outgoing prompt").w_full().gap(16.0).pb(24.0)
            .child(crate::transcript::avatar(s, &prompt, false)).child(body));
    }
    out
}

#[cfg(test)] mod tests {
    use super::*;
    use rune::{Env, Runtime, TextEdit};
    #[test] fn insert_native_selection_replacement_stays_in_the_native_field() {
        let mut state = crate::initial(); state.demo = false; state.replay_mode = false;
        state.composer = composer::Composer::new(true); state.composer.expanded = true;
        state.preferences.vim = Some(true); state.thread = Some("1580548865910898688".into());
        let thread = state.thread.clone().unwrap();
        state.composer.drafts.insert(thread.clone(), composer::Draft { text: TextEdit::new("one café tail"), files: vec![] });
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
            state.composer.drafts.insert(thread.clone(), composer::Draft { text: TextEdit::new("café\n尾 tail"), files: vec![] });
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
            state.composer.drafts.insert(thread.clone(), composer::Draft { text: edit, files: vec![] });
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
        state.composer.drafts.insert(state.thread.clone().unwrap(), composer::Draft { text: TextEdit::new(prompt), files: vec![] });
        let mut rt = Runtime::new(state, |s, _| col().w_full().h_full().child(view(s)), (1000.0, 800.0), Env::new(true, 1.0));
        rt.set_system_reduced_motion(true); rt.frame(0.0);
        rt.presented("composer-grow").unwrap().0[3]
    }
    #[test] fn compact_editor_grows_then_scrolls_instead_of_filling_the_window() {
        let short = height("Hello"); let medium = height("One\nTwo\nThree\nFour"); let long = height(&"More\n".repeat(50));
        assert!(short >= 62.0 && short < medium, "short={short}, medium={medium}");
        assert!(long <= 180.0 && long >= medium, "long={long}, medium={medium}");
    }
}
