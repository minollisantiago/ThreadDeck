//! Read-only help. The filter owns no draft state; command execution stays in the composer.
use crate::{State, command_picker, dialogs, interface_popup::glyph, shell::{self, Popup}};
use rune::{El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text, text_input};

#[derive(Default)]
pub struct Reference { commands: bool, filter: TextEdit }

pub fn open(s: &mut State, tx: &mut Tx) {
    s.keyboard_reference = Reference::default();
    s.shell.popup = Some(Popup::Shortcuts);
    tx.focus("popup-close", true);
}

fn heading(s: &State, title: &str) -> El {
    text(title.to_uppercase()).role("heading").font(TextStyle::new(11.0,400.0).tracking(0.8))
        .color(s.preferences.theme().subtle).w_full().wrap().mt(22.0).mb(12.0)
}

fn entry(s: &State, key: &str, description: &str, command: bool) -> El {
    let t = s.preferences.theme();
    let narrow = s.responsive.width <= 480.0;
    let label = text(key).font(TextStyle::new(11.0,400.0).lh(21.6)).selectable(true)
        .color(if command { t.ink } else { t.text }).wrap_anywhere();
    let detail = text(description).font(TextStyle::new(12.0,400.0).lh(21.6)).color(t.muted).wrap_anywhere();
    let line = if narrow { col().gap(4.0).child(label.w_full()).child(detail.w_full()) }
        else {
            let width = ((s.responsive.width - 32.0).min(620.0) - 58.0) * 0.4;
            row().gap(16.0).items_start().child(label.w(width.max(150.0))).child(detail.grow(1.0).min_w(0.0))
        };
    line.w_full().py(10.0).border_sides([0.0,0.0,1.0,0.0],t.rule)
}

fn keybinds(s: &State) -> El {
    let mut body = col().w_full().px(20.0);
    for (title, keys) in [
        ("Navigation", &[
            ("Ctrl+K", "Find a session; press again to toggle between title search and message history"),
            ("Ctrl+N", "Choose a project for a new session"),
            ("Ctrl+Shift+N", "New session in the currently selected project"),
            ("Ctrl+J", "New channel / discover projects"),
            ("Ctrl+Tab", "Open the session finder (desktop)"),
            ("Space, Space", "Find a session, outside text fields and controls"),
            ("/", "Open the session finder, outside text fields"),
            ("Esc", "Clear and leave search"),
            ("↑ / ↓ · Enter", "Select and open a result in the session finder"),
            ("Ctrl+Shift+K", "Search published history directly"),
            ("Ctrl+F", "Find in the current conversation"),
            ("Alt+← / →", "Go back or forward in navigation history"),
        ][..]),
        ("Recording and calls", &[
            ("Ctrl+R", "Record an audio prompt. Press again to stop and attach without sending. In the Vim editor, Ctrl+R stays with Vim."),
            ("Ctrl+Shift+R", "Record a screen prompt with the Windows recorder installed"),
            ("Ctrl+Enter", "Finish and send a live or paused recording. Queues if the agent is working."),
            ("Ctrl+Shift+Space", "Start or end a live call with the Voice plugin enabled"),
        ][..]),
        ("Drafting", &[
            ("Ctrl+P", "Focus the composer"),
            ("Ctrl+P, then P", "Expand or restore the Markdown editor"),
            ("Enter", "Newline in the message draft"),
            ("Ctrl+Enter", "Send now (interrupts a working turn), from the composer"),
            ("Ctrl+Shift+Enter", "Queue the prompt, from the composer"),
            ("Ctrl+V", "Paste an image into the prompt as an attachment"),
            ("/", "Show commands and skills at the start of a prompt"),
            ("↑ / ↓ · Tab or Enter", "Choose and insert a command or skill without sending"),
            ("Ctrl+Q", "Start a block selection in Vim Normal mode"),
            ("Esc", "Leave prompt focus for app shortcuts; in the expanded Vim editor, return to Normal mode without leaving focus"),
        ][..]),
        ("Dialogs and previews", &[
            ("Esc", "Close the current dialog or return from HTML preview"),
            ("Tab / Shift Tab", "Move between controls in a dialog"),
        ][..]),
    ] {
        body = body.child(heading(s,title));
        for &(key,description) in keys { body = body.child(entry(s,key,description,false)); }
    }
    body.child(text("Vim navigation applies only inside the expanded editor when Vim is enabled.")
        .font(TextStyle::new(11.0,400.0).lh(19.8)).color(s.preferences.theme().subtle).w_full().wrap().pt(24.0).pb(16.0))
}

fn commands(s: &State) -> El {
    let t = s.preferences.theme();
    let paragraph = |value: &str| text(value).font(TextStyle::new(12.0,400.0).lh(22.2)).color(t.muted).w_full().wrap_anywhere().my(16.0);
    let mut body = col().w_full().px(20.0).pb(8.0).child(paragraph("Available through Kimaki for the selected conversation’s project. Type a listed slash command in the composer, followed by any arguments, then send it."));
    if s.thread.is_none() || s.project_draft.is_some() || s.demo || s.replay_mode {
        body = body.child(paragraph("Open an existing conversation to browse its catalog here. In a new conversation, type / in the composer to load the selected project’s commands and skills when supported by the bridge.").role("status"));
    } else if !command_picker::catalog_supported(s) {
        body = body.child(paragraph("Command catalog unavailable for this conversation.").role("status"));
    } else {
        let filter = &s.keyboard_reference.filter;
        body = body.child(text_input(filter, TextStyle::new(12.0,400.0)).key("reference-filter").single_line()
            .label("Filter commands and skills").placeholder("Filter commands and skills…",t.subtle)
            .color(t.text).w_full().min_w(0.0).py(10.0).px(12.0).fill(t.ground).radius(8.0).border(1.0,t.rule)
            .focus_ring(2.0,2.0,t.accent).on_edit(|s: &mut State| &mut s.keyboard_reference.filter)
            .on_input_change(|_: &mut State, tx: &mut Tx| tx.scroll_to_y("reference-commands-content",0.0)));
        if let Some(error) = &s.commands.error {
            body = body.child(paragraph(error).role("alert"))
                .child(dialogs::action(s,"reference-retry","Retry",false,false,|s,tx| {
                    command_picker::refresh(s); tx.focus("reference-filter",true);
                }));
        } else if !s.commands.loaded {
            body = body.child(paragraph("Loading project commands and skills…").role("status"));
        } else {
            let query = filter.text.to_lowercase();
            let mut found = false;
            for (kind,title) in [("control","Session controls"),("command","Project slash commands"),("skill","Skills")] {
                let mut matches: Vec<_> = s.commands.entries.iter().filter(|e| e.kind == kind && command_picker::available(s,e)).filter_map(|e| {
                    let name = command_picker::spelling(e, &s.commands.entries);
                    let desc = e.description.as_deref().unwrap_or("");
                    format!("{name} {desc}").to_lowercase().contains(&query).then_some((name,e))
                }).collect();
                if matches.is_empty() { continue; }
                found = true;
                matches.sort_by_cached_key(|(name,_)| name.to_lowercase());
                body = body.child(heading(s,&format!("{title} · {}",matches.len())));
                for (name,e) in matches {
                    let desc = e.description.as_deref().filter(|v| !v.is_empty()).unwrap_or("No description provided.");
                    body = body.child(entry(s,&name,&format!("{} · {desc}",command_picker::category(e)),true));
                }
            }
            if !found { body = body.child(paragraph(if query.is_empty() { "No commands or skills are available for this project." } else { "No matching commands or skills." }).role("status")); }
        }
    }
    body.child(heading(s,"Kimaki app actions"))
        .child(entry(s,"Send / Queue","Send a prompt or queue it while a turn is working.",false))
        .child(entry(s,"Send now / interrupt","Interrupt the working turn with your next prompt.",false))
        .child(entry(s,"Stop","Stop the turn and clear queued prompts, after confirmation.",false))
        .child(paragraph("Skills and session controls require Send now and cannot be queued. /rename opens the existing rename dialog; an optional title pre-fills it. /models (alias /model) selects a model; /thinking, /variants, /effort and /model-variant select its variant. MCP prompts use /server:prompt; arbitrary MCP tool calls are not slash commands. Bot-management slash commands other than these session controls, and Discord interaction answers, still require Discord.").color(t.subtle).pt(16.0).border_sides([1.0,0.0,0.0,0.0],t.rule))
}

pub fn view(s: &State, viewport: (f32,f32)) -> El {
    if s.shell.popup != Some(Popup::Shortcuts) { return el(); }
    let t = s.preferences.theme();
    let show_commands = s.keyboard_reference.commands;
    let mut tabs = row().role("group").label("Help section").w_full().gap(8.0).px(20.0).py(12.0).border_sides([0.0,0.0,1.0,0.0],t.rule);
    for (key, label, selected) in [("reference-keys","Keybinds",false),("reference-commands","Commands & skills",true)] {
        let active = selected == show_commands;
        tabs = tabs.child(dialogs::press(el().key(key).role("button").label(label).checked(active).focusable(true)
            .px(10.0).py(8.0).radius(8.0).focus_ring(2.0,2.0,t.accent).fill(if active {t.row} else {rune::Color::TRANSPARENT})
            .child(text(label).font(dialogs::font(12.0)).color(if active {t.ink} else {t.muted})), move |s,_| {
                if s.keyboard_reference.commands != selected {
                    s.keyboard_reference = Reference { commands: selected, ..Default::default() };
                }
            }));
    }
    let header = row().w_full().gap(12.0).padding(20.0).center_y().border_sides([0.0,0.0,1.0,0.0],t.rule)
        .child(glyph("Keyboard",18.0,t.accent))
        .child(text("Keyboard shortcuts").role("heading").font(TextStyle::new(15.0,500.0).tracking(-0.3)).grow(1.0).color(t.text))
        .child(dialogs::close_button(s,"popup-close","Close keyboard shortcuts",shell::close).size(28.0,28.0));
    let scroll = col().key(if show_commands {"reference-commands-content"} else {"reference-keys-content"})
        .w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(if show_commands { commands(s) } else { keybinds(s) });
    let panel = dialogs::frame(s,"keyboard-reference",620.0).h((viewport.1*0.85).min(800.0)).padding(1.0)
        .role("dialog").label("Keyboard shortcuts").focus_return("settings-trigger").modal_tx(true,shell::close)
        .child(header).child(tabs).child(scroll);
    el().absolute(0.0,0.0).w_full().h_full().padding(16.0).center().backdrop_blur(4.0)
        .fill(rune::Color::BLACK.alpha(8.0/15.0)).child(panel)
}
