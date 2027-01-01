//! Native frontend for the existing Kimaki bridge; no service management.
#![forbid(unsafe_code)]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod client;
mod published_attachments;
mod attachments;
mod html_preview;
mod html_policy;
mod audio_prompt;
mod audio_playback;
mod audio_recording;
mod screen_prompt;
mod voice_ui;
mod appearance;
mod identity;
mod chat_header;
mod transcript;
mod regional;
mod rich_text;
mod rich_content;
mod agent_choices;
mod reading;
mod unread;
mod draft_store;
mod catch_up;
mod session_controls;
mod model_picker;
mod command_picker;
mod pins;
mod thread_limits;
mod responsive;
mod editor_presentation;
mod project_browser;
mod rename;
mod startup;
mod startup_ui;
mod loading_loom;
mod window_chrome;
mod window_state;
mod live_snapshot;
mod desktop_identity;
mod thread_windows;
mod project_create;
mod conversation_empty;
mod startup_navigation;
mod schedules;
mod schedule_ui;
mod proposals;
mod proposal_ui;
mod operation_journal;
mod schedule_operations;
mod schedule_editor;
mod proposal_actions;
mod proposal_launch;
mod proposal_delivery;
mod proposal_resolution;
mod plugins;
mod voice_call;
mod calendar;
mod calendar_collection;
mod upload_storage;
mod upload_refs;
mod later;
mod read_actions;
mod desktop;
mod compose_ui;
mod vim_editor;
mod shell;
mod workspace_rail;
mod sidebar_resize;
mod audio_bridge;
mod inline_audio;
mod local_preview;
mod profile_popup;
mod dialogs;
mod retention;
mod attachment_preview;
mod accent_card;
mod interface_popup;
mod keyboard_reference;
mod moonlight;
mod composer_chrome;
mod composer;
mod navigation;
mod route_history;
mod finder;
mod gpu;
mod history_search;
mod search_workspace;
mod replay;
mod ui;
mod typography;

use client::{Message, Page, Project, Session, Update};
use replay::Replay;
use rune::{App, AppSpec, Latest, Tx};
use std::time::Duration;
use std::collections::{HashMap, HashSet};

struct State {
    port: u16,
    demo: bool,
    projects: Vec<Project>,
    project: usize,
    thread: Option<String>,
    project_draft: Option<String>,
    choosing_project: bool,
    project_picker: project_create::Picker,
    title: String,
    messages: Vec<Message>,
    status: String,
    transcript_stale: bool,
    history_error: Option<String>,
    clipboard: rich_text::Feedback,
    inventory: live_snapshot::Subscription,
    history: Latest<(u64, Result<Update, String>)>,
    generation: u64,
    cursor: String,
    busy: bool,
    next_poll: f64,
    replay_mode: bool,
    replay: Replay,
    away: bool,
    changed_while_away: bool,
    live_changes: usize,
    renderer: String,
    finder: finder::Finder,
    search: history_search::Search,
    before: Option<String>,
    older: Latest<(u64, String, Result<Page, String>)>,
    loading_older: bool,
    older_error: Option<String>,
    paged: bool,
    deleted: HashSet<String>,
    composer: composer::Composer,
    voice_ui: voice_ui::Visuals,
    preview: attachments::Preview,
    inline_audio: inline_audio::Audio,
    local_preview: Option<local_preview::Host>,
    preview_rotation: local_preview::Rotation,
    profile_popup: profile_popup::ProfilePopup,
    keyboard_reference: keyboard_reference::Reference,
    thumbnails: attachments::Thumbnails,
    downloads: attachments::Downloads,
    navigation: navigation::Navigation,
    routes: route_history::History,
    seen: HashMap<String, u64>,
    inventory_busy: bool,
    preferences: appearance::Preferences,
    shell: shell::Shell,
    moonlight: Option<moonlight::Scene>,
    identity: identity::Identity,
    chat_header: chat_header::Header,
    reading: reading::Reading,
    unread: unread::Unread,
    draft_store: draft_store::Store,
    catch_up: catch_up::CatchUp,
    window_focused: bool,
    controls: session_controls::Controls,
    choices: agent_choices::Choices,
    models: model_picker::Picker,
    commands: command_picker::Picker,
    pins: pins::Pins,
    project_browser: project_browser::Browser,
    rename: rename::Rename,
    retention: retention::Manager,
    upload_storage: upload_storage::Storage,
    schedules: schedules::Workspace,
    proposals: proposals::Workspace,
    plugins: plugins::Workspace,
    voice_call: voice_call::Call,
    upload_refs: upload_refs::References,
    window_state: window_state::Store,
    later: later::Shared,
    later_observed: HashSet<String>,
    manual_unread: read_actions::Shared, manual_observed: HashSet<String>, manual_read_allowed: bool,
    startup: std::sync::Arc<startup::Startup>, startup_status: Option<startup::Status>,
    startup_loom: loading_loom::Motion,
    // Virtual transcript rows receive State but no Cx. Refresh on each root view.
    transcript_reduced_motion: std::cell::Cell<bool>,
    conversation_empty: conversation_empty::Empty,
    startup_navigation: startup_navigation::Navigation,
    responsive: responsive::Layout,
    detached: bool, pending_thread: Option<Session>,
    windows: thread_windows::Registry,
    desktop: desktop::Shared, desktop_waker: Option<rune::Waker>, desktop_id: String, window_visible: bool,
}

impl State {
    fn conversation_visible(&self) -> bool {
        !self.project_browser.open && self.moonlight.is_none() && !self.catch_up.visible && !self.plugins.visible && !self.proposals.visible && !self.schedules.visible && !self.retention.open
    }
    fn draft_key(&self) -> Option<&String> { self.project_draft.as_ref().or(self.thread.as_ref()) }
    fn composer_stale(&self) -> bool { if self.project_draft.is_some() { !self.chat_header.connected() } else { self.transcript_stale } }
    fn save_preferences(&mut self) {
        if self.demo { return; }
        self.shell.error = appearance::save(&self.preferences).err().map(|e| format!("Could not save preferences: {e}"));
    }
    fn shown_messages(&self) -> &[Message] { if self.replay_mode { &self.replay.messages } else { &self.messages } }
    fn viewport_key(&self) -> String { if self.replay_mode { "replay-scroll".into() } else { format!("live-scroll-{}", self.generation) } }
}

fn load_older(s: &mut State) {
    if s.demo || s.replay_mode || s.loading_older { return; }
    let (Some(thread), Some(before)) = (s.thread.clone(), s.before.clone()) else { return; };
    s.loading_older = true;
    s.older_error = None;
    s.older.request((s.port, thread, before, s.generation), |(port, thread, before, generation)| {
        let page = client::fetch_page(port, &thread, &before);
        (generation, before, page)
    });
}

fn refresh(s: &mut State) {
    if s.demo || s.inventory_busy { return; }
    s.inventory_busy = true;
    s.status = "Loading projects…".into();
    s.inventory.request();
}

fn request_history(s: &mut State) {
    if s.demo || s.replay_mode || s.busy { return; }
    let Some(thread) = s.thread.clone() else { return; };
    s.busy = true;
    s.history.request((s.port, thread, s.cursor.clone(), s.generation), |(port, id, cursor, generation)| {
        (generation, client::fetch_update(port, &id, &cursor))
    });
}

fn open_thread(s: &mut State, session: Session, tx: &mut Tx) {
    s.project_browser.open = false;
    let Some(id) = session.thread_id.as_ref() else { return; };
    if !(17..=20).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_digit()) { return; }
    if !s.detached && !s.demo { s.startup_navigation.remember(&session.id); }
    let from_drawer=responsive::is_open(s);s.responsive.drawer=false;
    retention::close(s, tx);
    s.moonlight = None;
    s.schedules.visible = false;
    s.proposals.visible = false;
    s.plugins.visible = false;
    read_actions::entering(s);
    if s.thread.as_deref() == Some(id) && !s.replay_mode {
        if s.finder.active { route_history::checkpoint(s); }
        s.finder.clear();
        catch_up::leave(s, tx);if from_drawer{tx.focus(format!("composer-{id}"),true);} return;
    }
    route_history::checkpoint(s);
    s.finder.clear();
    reading::leave(s, tx);
    s.project_draft = None;
    if let Some(project) = s.projects.iter().position(|p| p.sessions.iter().any(|item| item.thread_id == session.thread_id)) { s.project = project; }
    chat_header::select(s, &session);
    let id = id.clone();
    if !s.composer.drafts.contains_key(&id) { let draft = s.draft_store.load(&id); s.composer.drafts.insert(id.clone(), draft); }
    s.composer.expanded = false; s.composer.editor_anchor = None; s.composer.editor_prefix = None;
    s.composer.dragging = false;
    s.controls.stop_thread = None; s.controls.status = None;
    s.models.open = false;
    s.commands.open = false;
    s.navigation = navigation::Navigation::default();
    s.clipboard = Default::default();
    s.preview.close();
    s.thumbnails.clear();
    s.thread = Some(id);
    unread::enter(s);
    s.title = session.title;
    if s.detached { tx.set_title(format!("{} · ThreadDeck Rust", s.title)); }
    s.messages.clear();
    s.transcript_stale = true;
    s.history_error = None;
    s.cursor.clear();
    s.generation += 1;
    s.busy = false;
    s.live_changes = 0;
    s.before = None;
    s.loading_older = false;
    s.older_error = None;
    s.paged = false;
    s.deleted.clear();
    s.away = false;
    s.changed_while_away = false;
    s.replay.running = false;
    s.replay_mode = s.demo;
    s.status = if s.demo { "Synthetic replay · no network requests" } else { "Loading published messages…" }.into();
    reading::restore(s, tx);
    s.catch_up.visible = false; s.catch_up.anchor = None;
    if from_drawer{if let Some(id)=&s.thread{tx.focus(format!("composer-{id}"),true);}}
    request_history(s);
}

fn show_replay(s: &mut State) {
    s.preview.close();
    s.replay_mode = true;
    s.replay.last_tick = None;
    s.away = false;
    s.changed_while_away = false;
}

fn show_live(s: &mut State) {
    if s.demo { return; }
    s.replay_mode = false;
    s.replay.running = false;
    s.away = false;
    s.next_poll = 0.0;
}

fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if s.startup.configured {
        let status = s.startup.status(); changed |= s.startup_status.as_ref() != Some(&status); s.startup_status = Some(status);
        tx.wake_after(Duration::from_millis(500));
    }
    if let Some(session) = s.pending_thread.take() { tx.set_title(format!("{} · ThreadDeck Rust", session.title)); open_thread(s, session, tx); changed = true; }
    changed |= thread_windows::poll(s);
    changed |= desktop::poll(s, tx);
    changed |= screen_prompt::poll(s, tx);
    if audio_recording::poll(s, tx) {
        let live = &s.composer.recording.live;
        s.voice_ui.sample(now, &live.state, &live.peaks);
        changed=true;
    }
    changed |= inline_audio::poll(s, now, tx);
    changed |= local_preview::poll(s, tx);
    changed |= s.composer.poll(s.port, now, s.demo, s.controls.supports("audio-prompt"), tx);
    changed |= editor_presentation::poll(s,now,tx);
    changed |= project_create::poll(s, tx);
    changed |= draft_store::poll(s, now, tx);
    changed |= attachments::poll_preview(s,tx);
    if s.preview.renderer.is_some() || s.preview.player.is_some() { tx.wake_after(Duration::from_millis(250)); }
    changed |= s.downloads.poll();
    changed |= s.identity.poll();
    if let Some(report) = gpu::take() {
        s.renderer = format!("{} · {} · {}", report.backend, report.adapter,
            if report.hardware { "hardware GPU" } else { "SOFTWARE RENDERING" });
        changed = true;
    }
    changed |= s.search.poll(s.finder.active && s.finder.mode == finder::Mode::History,
        s.demo, s.port, &s.finder.query.text, now, tx);
    if s.finder.active && s.finder.mode == finder::Mode::History && !s.search.loading {
        let selected = s.finder.selected.min(s.search.hits().len().saturating_sub(1));
        if selected != s.finder.selected {
            s.finder.selected = selected;
            changed = true;
            if !s.search.hits().is_empty() { tx.scroll_into_view(format!("finder-hit-{selected}")); }
        }
    }
    if let Some(result) = s.inventory.take() {
        s.inventory_busy = s.inventory.busy();
        changed = true;
        match result {
            Ok(mut snapshot) => {
                desktop::accept(s, &snapshot);
                s.chat_header.accept_snapshot(&snapshot, now);
                for project in &mut snapshot.projects {
                    project.sessions.sort_by_key(|session| std::cmp::Reverse(session.updated_at));
                    for session in &project.sessions {
                        if let Some(id) = &session.thread_id {
                            s.seen.entry(id.clone()).or_insert(0);
                        }
                    }
                }
                s.projects = snapshot.projects;
                s.retention.inventory_changed();
                s.startup_navigation.inventory_updated();
                s.finder.reindex(&s.projects);
                if s.finder.active && !s.finder.hits.is_empty() { tx.scroll_into_view("finder-hit-0"); }
                s.project = s.project.min(s.projects.len().saturating_sub(1));
                s.status = format!("Existing backend · 127.0.0.1:{}", s.port);
            }
            Err(error) => {
                if s.projects.is_empty() && let Some(snapshot) = s.inventory.cached() { s.projects = snapshot.projects; s.retention.inventory_changed(); s.finder.reindex(&s.projects); }
                desktop::disconnected(s); s.chat_header.invalidate(); s.status = error;
            }
        }
    }
    if let Some((generation, result)) = s.history.take() {
        if generation == s.generation {
            s.busy = false;
            s.next_poll = now + 0.5;
            match result {
                Ok(update) => {
                    s.history_error = None;
                    let replaced = update.replace;
                    if replaced && !s.paged && !s.loading_older { s.before = update.before.clone(); }
                    for change in &update.changes {
                        match change {
                            client::Change::Delete(id) => { s.deleted.insert(id.clone()); }
                            client::Change::Upsert(message) => { s.deleted.remove(&message.id); }
                        }
                    }
                    let (cursor, stale, count) = client::apply(&mut s.messages, update, s.paged || s.loading_older);
                    s.transcript_stale = stale;
                    s.cursor = cursor;
                    s.live_changes += count;
                    if count > 0 && !s.replay_mode {
                        if s.away { s.changed_while_away = true; }
                        else if !replaced && !s.loading_older && !s.navigation.active && s.navigation.target.is_none()
                            && s.conversation_visible() && !s.composer.expanded && !s.preview.open && !s.finder.active {
                            // Rune unpins on the first upward wheel event. Re-pin on
                            // published changes within Electron's near-bottom range.
                            tx.scroll_to_bottom(s.viewport_key());
                        }
                    }
                    let status = if stale {
                        "Backend reports stale data · retrying".into()
                    } else {
                        format!("{} loaded messages · live edits every 500 ms · virtualized history", s.messages.len())
                    };
                    changed |= count > 0 || replaced || s.status != status;
                    s.status = status;
                }
                Err(error) => {
                    s.history_error = Some(error.clone());
                    s.transcript_stale = true;
                    changed |= s.status != error;
                    s.status = error;
                    s.next_poll = now + 3.0;
                }
            }
        }
    }
    if let Some((generation, requested_before, result)) = s.older.take() {
        if generation == s.generation {
            s.loading_older = false;
            changed = true;
            match result {
                Ok(page) => {
                    if page.before.as_deref() == Some(&requested_before) {
                        s.older_error = Some("History cursor did not advance. Try again later.".into());
                    } else {
                        for message in page.messages {
                            if !s.deleted.contains(&message.id) && !s.messages.iter().any(|m| m.id == message.id) { s.messages.push(message); }
                        }
                        s.messages.sort_by(|a, b| a.timestamp.cmp(&b.timestamp).then_with(|| a.id.cmp(&b.id)));
                        s.before = page.before;
                        s.paged = true;
                        reading::keep_prepend(s, tx);
                        s.older_error = page.stale.then(|| "Backend reports stale history; displayed messages may be out of date.".into());
                    }
                }
                Err(error) => s.older_error = Some(error),
            }
        }
    }
    if s.replay_mode {
        if s.replay.tick(now) {
            changed = true;
            if s.away { s.changed_while_away = true; }
        }
        if s.replay.running { tx.wake_after(Duration::from_millis(50)); }
    } else if !s.demo && s.thread.is_some() {
        if !s.busy && now >= s.next_poll { request_history(s); }
        if !s.busy { tx.wake_after(Duration::from_secs_f64((s.next_poll - now).max(0.01))); }
    }
    changed |= navigation::poll(s, tx);
    changed |= unread::poll(s, tx);
    changed |= s.chat_header.poll(now, tx);
    changed |= s.clipboard.poll(now, tx);
    changed |= s.thumbnails.poll(s.generation, s.port);
    changed |= attachments::poll_pills(s, tx);
    changed |= read_actions::poll(s);
    changed |= startup_navigation::poll(s, tx);
    changed |= catch_up::poll(s, now, tx);
    changed |= session_controls::poll(s, now, tx);
    changed |= s.choices.poll(&s.messages);
    changed |= model_picker::poll(s);
    changed |= command_picker::poll(s, now);
    changed |= project_browser::poll(s, tx);
    changed |= rename::poll(s, tx);
    changed |= retention::poll(s, now, tx);
    changed |= upload_storage::poll(s);
    changed |= schedules::poll(s, now, tx);
    changed |= proposals::poll(s, now, tx);
    changed |= plugins::poll(s, now);
    changed |= voice_call::poll(s, now);
    changed |= calendar::poll(s, now, tx);
    changed |= upload_refs::poll(s, now, tx);
    changed |= window_state::poll(s, tx);
    changed |= later::poll(s);
    changed
}

fn initial() -> State {
    let stress = std::env::args().any(|a| a == "--stress");
    let demo = stress || std::env::args().any(|a| a == "--demo");
    let startup = startup::shared(demo);
    let replay_mode = !stress && (demo || std::env::args().any(|a| a == "--replay"));
    let port = startup.port.map(|port| port.to_string()).unwrap_or_else(|| std::env::var("THREADDECK_RUNE_PORT").unwrap_or_else(|_| "43127".into()))
        .parse::<u16>().expect("THREADDECK_RUNE_PORT must be a valid port number");
    assert!(port >= 1024, "Use an unprivileged backend port");
    let mut replay = Replay::new();
    let (preferences, preference_error) = appearance::load(demo);
    replay.running = std::env::args().any(|a| a == "--replay");
    let catch_up = catch_up::CatchUp::new(demo);
    State {
        port, demo,
        projects: if demo { vec![Project { id: "demo".into(), name: "ThreadDeck".into(), sessions: vec![
            Session { id: String::new(), title: "Native streaming experiment".into(), thread_id: Some("1580548865910898688".into()), guild_id: None, status: "replay".into(), updated_at: 3, response_at: None, agent_count: 0 },
            Session { id: String::new(), title: "Search worker performance".into(), thread_id: Some("1580548865910898689".into()), guild_id: None, status: "idle".into(), updated_at: 2, response_at: None, agent_count: 0 },
            Session { id: String::new(), title: "Windows GPU rendering".into(), thread_id: Some("1580548865910898690".into()), guild_id: None, status: "idle".into(), updated_at: 1, response_at: None, agent_count: 0 },
        ] }, Project { id: "sandbox".into(), name: "Sandbox".into(), sessions: vec![
            Session { id: String::new(), title: "Café Unicode navigation".into(), thread_id: Some("1580548865910898691".into()), guild_id: None, status: "idle".into(), updated_at: 6, response_at: None, agent_count: 0 },
            Session { id: String::new(), title: "Fuzzy matching playground".into(), thread_id: Some("1580548865910898692".into()), guild_id: None, status: "idle".into(), updated_at: 5, response_at: None, agent_count: 0 },
            Session { id: String::new(), title: "Native streaming sandbox".into(), thread_id: Some("1580548865910898693".into()), guild_id: None, status: "idle".into(), updated_at: 4, response_at: None, agent_count: 0 },
        ] }] } else { vec![] },
        project: 0, thread: stress.then(|| "1580548865910898688".into()), project_draft: None, choosing_project: false, project_picker: Default::default(),
        title: if stress { "1,000-message virtualized history · synthetic" } else { "Threads" }.into(),
        messages: if stress { replay::stress_messages() } else { vec![] },
        status: if stress { "Synthetic dataset · no network requests · variable-height rows" }
            else { "Select a thread · existing backend only" }.into(),
        transcript_stale: true,
        history_error: None,
        clipboard: Default::default(),
        inventory: live_snapshot::Subscription::new(port, demo), history: Latest::default(), generation: 0,
        cursor: String::new(), busy: false, next_poll: 0.0, replay_mode, replay,
        away: false, changed_while_away: false, live_changes: 0,
        renderer: "Renderer initializing…".into(),
        finder: finder::Finder::new(),
        search: history_search::Search::new(), before: None, older: Latest::default(), loading_older: false,
        older_error: None, paged: false, deleted: HashSet::new(),
        composer: composer::Composer::new(demo), voice_ui: voice_ui::Visuals::default(), navigation: navigation::Navigation::default(),
        routes: route_history::History::default(),
        preview: attachments::Preview::new(),
        inline_audio: Default::default(),
        local_preview: None,
        preview_rotation: Default::default(),
        profile_popup: Default::default(),
        keyboard_reference: Default::default(),
        thumbnails: attachments::Thumbnails::new(),
        downloads: attachments::Downloads::new(),
        seen: catch_up.initial_read.clone(), inventory_busy: false,
        preferences, shell: shell::Shell::new(preference_error), moonlight: None, identity: identity::Identity::new(),
        chat_header: chat_header::Header::default(),
        reading: reading::Reading::default(),
        unread: unread::Unread::default(),
        draft_store: draft_store::Store::new(demo),
        catch_up, window_focused: true,
        controls: session_controls::Controls::new(),
        choices: Default::default(),
        models: model_picker::Picker::new(),
        commands: command_picker::Picker::new(),
        pins: pins::Pins::new(demo),
        project_browser: project_browser::Browser::new(),
        rename: rename::Rename::new(),
        retention: retention::Manager::new(),
        upload_storage: Default::default(),
        schedules: schedules::Workspace::new(port),
        proposals: proposals::Workspace::new(port),
        plugins: plugins::Workspace::new(port),
        voice_call: Default::default(),
        upload_refs: Default::default(),
        window_state: window_state::Store::new("main".into()),
        later: later::new(demo),
        later_observed: HashSet::new(),
        manual_unread: read_actions::new(demo), manual_observed: HashSet::new(), manual_read_allowed: true,
        startup, startup_status: None,
        startup_loom: Default::default(),
        transcript_reduced_motion: Default::default(),
        conversation_empty: Default::default(),
        startup_navigation: Default::default(),
        responsive: Default::default(),
        detached: false, pending_thread: None, windows: Default::default(),
        desktop: desktop::Desktop::new(demo), desktop_waker: None, desktop_id: uuid::Uuid::new_v4().to_string(), window_visible: true,
    }
}

fn window_focus(s: &mut State, focused: bool, tx: &mut Tx) {
    s.window_focused = focused;
    if focused {
        catch_up::sync(s); pins::sync(s); later::sync(s); read_actions::sync(s);
    } else {
        // A second key after switching windows starts a new gesture. Leave the
        // focused control, draft selection, and open search local to this window.
        s.composer.editor_prefix = None;
        s.finder.space_prefix = None;
        s.startup_loom.release_pointer(tx.t());
    }
}

fn application(detached: bool) -> App<State> {
    let title = "ThreadDeck · Rust client";
    let mut spec = AppSpec::new(title, (if detached { 960.0 } else { 1440.0 }, if detached { 800.0 } else { 940.0 }), initial, ui::view);
    spec.min_size = Some(window_state::MIN_SIZE);
    spec.fonts = typography::FONTS;
    spec.families = typography::FAMILIES;
    spec.setup = Some(|s: &mut State, waker| {
        s.desktop_waker = Some(waker.clone());
        s.finder.reindex(&s.projects);
        s.inventory.set_waker(waker.clone());
        s.history.set_waker(waker.clone());
        s.older.set_waker(waker.clone());
        s.search.worker.set_waker(waker.clone());
        s.composer.worker.set_waker(waker.clone());
        s.draft_store.worker.set_waker(waker.clone());
        s.catch_up.worker.set_waker(waker.clone()); s.catch_up.persist.set_waker(waker.clone());
        s.controls.info_worker.set_waker(waker.clone()); s.controls.abort_worker.set_waker(waker.clone());
        s.models.worker.set_waker(waker.clone());
        s.models.save_worker.set_waker(waker.clone());
        s.project_browser.worker.set_waker(waker.clone());
        s.rename.worker.set_waker(waker.clone());
        s.retention.worker.set_waker(waker.clone());
        s.upload_storage.worker.set_waker(waker.clone());
        s.schedules.worker.set_waker(waker.clone());
        s.proposals.worker.set_waker(waker.clone());
        s.schedules.ops.worker.set_waker(waker.clone());
        s.schedules.ops.link.set_waker(waker.clone());
        s.upload_refs.worker.set_waker(waker.clone());
        s.commands.worker.set_waker(waker.clone());
        s.composer.uploads.set_waker(waker.clone());
        s.preview.worker.set_waker(waker.clone());
        s.preview.cache = Some(rune::ImageCache::new(waker.clone()));
        s.thumbnails.cache = Some(rune::ImageCache::new(waker.clone()));
        s.composer.pills.cache = Some(rune::ImageCache::new(waker.clone()));
        s.thumbnails.worker.set_waker(waker.clone());
        s.downloads.worker.set_waker(waker.clone());
        s.identity.worker.set_waker(waker.clone());
        s.identity.avatar_worker.set_waker(waker.clone());
        s.identity.cache = Some(rune::ImageCache::new(waker.clone()));
        s.voice_ui.load(s.identity.cache.as_ref().unwrap());
        s.shell.load_icons(waker.clone());
        gpu::set_waker(waker);
    });
    spec.poll = Some(poll);
    spec.on_key = Some(shell::input_key);
    let app = App::new(spec).args(std::env::args().skip(1).filter(|arg| !arg.starts_with("--launch-services=") && arg != "--native-chrome").collect::<Vec<_>>()).srgb_blend(true).compositor(gpu::Probe::default())
        .on_focus(window_focus)
        .on_visibility(|s, visible, tx| { s.window_visible = visible; if !visible { s.startup_loom.release_pointer(tx.t()); } })
        .on_placement(window_state::observe)
        .on_close_request(|s, tx| if proposal_actions::can_close(s, tx) && schedule_editor::can_close(s, tx) && draft_store::flush(s) { catch_up::flush(s); window_state::flush(s); if desktop::close_to_tray(s) { rune::CloseResponse::Defer } else { rune::CloseResponse::Close } } else { rune::CloseResponse::Defer })
        .on_close(|s, _| desktop::closed(s))
        .on_quit_request(|s, tx| if proposal_actions::can_close(s, tx) && schedule_editor::can_close(s, tx) && draft_store::flush(s) { catch_up::flush(s); window_state::flush(s); rune::QuitResponse::Quit } else { rune::QuitResponse::Defer });
    let app = if window_chrome::enabled() { app.titlebar(rune::Titlebar::new(window_chrome::HEIGHT)) } else { app };
    let handle = app.handle();
    app.on_ready(move |window| {
        let window = window.clone(); let desktop_app = handle.clone(); handle.update(move |s, tx| {
            s.window_state.handle = Some(window.clone());
            if !s.detached && !s.demo && !s.replay_mode {
                s.startup_navigation = startup_navigation::Navigation::load(appearance::state_directory().join("last-session.json"));
            }
            desktop::install(s, window, desktop_app); s.inventory.connect(); s.inventory_busy = s.inventory.busy(); identity::request(s, s.preferences.profile.clone()); tx.request_poll();
        });
    })
}

fn main() {
    if desktop_identity::command_line() { return; }
    if let Err(error) = desktop_identity::initialize() { eprintln!("Desktop identity unavailable: {error}"); }
    // Provider setup is process-global, before any window's HTTPS workers.
    identity::initialize_tls();
    if std::env::args().any(|arg| arg == "--desktop-self-test") {
        if let Err(error) = desktop::native_smoke_test() { eprintln!("Desktop self-test failed: {error}"); std::process::exit(1); } return;
    }
    if cfg!(windows) && window_state::enabled() {
        // The display factory runs after DPI-aware monitor discovery, before the
        // first visible frame. application() supplies the filtered CLI arguments.
        rune::run_windows_with_args(Default::default(), [], |displays| {
            [rune::WindowSpec::from_app("main", window_state::restore(application(false), "main", displays))]
        });
    } else {
        window_state::restore(application(false), "main", &[]).run();
    }
}

fn detach(s: &mut State, session: Session) {
    thread_windows::open(s, session);
}
