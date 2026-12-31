//! Published proposal evidence. Reading never launches or changes decisions.
use crate::{State, client, shell};
use rune::{El, Latest, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use serde::Deserialize;

#[path = "proposal_empty.rs"]
pub(crate) mod empty;

pub const STATUSES: [(&str, &str); 6] = [("inbox", "Inbox"), ("all", "All"), ("progress", "In progress"), ("snoozed", "Snoozed"), ("done", "Done"), ("dismissed", "Dismissed")];
#[derive(Clone, Deserialize)]
pub struct Evidence { pub label: String, pub reference: String }
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt { pub id: String, pub state: String, pub thread_id: Option<String>, pub session_id: Option<String>, pub message_ids: Vec<String>, pub updated_at: u64, pub error: Option<String> }
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Launch { pub id: String, pub proposal_id: String, pub prompt: String, pub approach: String, pub receipt: Receipt, pub created_at: u64, pub resolved_at: Option<u64> }
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session { pub id: String, pub thread_id: String }
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub id: String, pub revision: String, pub project_id: String, pub key: String,
    pub title: String, pub summary: String, pub rationale: String, pub prompt: String,
    pub kind: String, pub effort: String, pub evidence: Vec<Evidence>, pub status: String,
    pub created_at: u64, pub reviewed_at: u64, pub updated_at: u64,
    pub snoozed_until: Option<u64>, pub decision_reason: String, pub session: Option<Session>, pub launch: Option<Launch>,
}
pub fn uuid(id: &str) -> bool { uuid::Uuid::parse_str(id).is_ok_and(|parsed| parsed.to_string() == id) }
fn bounded(value: &str, max: usize) -> bool { !value.trim().is_empty() && value.encode_utf16().count() <= max }
impl Proposal {
    pub fn pending(&self) -> bool { self.launch.as_ref().is_some_and(|l| l.resolved_at.is_none() && !(l.receipt.state == "submitted" && self.session.is_some())) }
    fn valid(&self) -> bool {
        uuid(&self.id) && uuid(&self.revision) && crate::identity::valid_id(&self.project_id)
            && bounded(&self.key, 160) && bounded(&self.title, 160) && bounded(&self.summary, 2000)
            && bounded(&self.rationale, 10_000) && bounded(&self.prompt, 40_000)
            && ["observed", "idea"].contains(&self.kind.as_str()) && ["small", "medium", "large", "explore"].contains(&self.effort.as_str())
            && STATUSES.iter().any(|(key, _)| *key != "all" && *key == self.status)
            && (1..=30).contains(&self.evidence.len()) && self.evidence.iter().all(|e| bounded(&e.label, 300) && bounded(&e.reference, 2000))
            && self.decision_reason.encode_utf16().count() <= 2000
            && self.session.as_ref().is_none_or(|s| !s.id.is_empty() && crate::identity::valid_id(&s.thread_id))
            && self.launch.as_ref().is_none_or(|l| uuid(&l.id) && l.proposal_id == self.id && l.receipt.id == l.id
                && ["plan", "investigate", "implement"].contains(&l.approach.as_str())
                && ["accepted", "creating", "publishing", "published", "transcribing", "dispatching", "submitted", "failed", "unknown"].contains(&l.receipt.state.as_str())
                && l.receipt.thread_id.as_ref().is_none_or(|id| crate::identity::valid_id(id))
                && l.receipt.session_id.as_ref().is_none_or(|id| !id.is_empty())
                && self.session.as_ref().is_none_or(|s| l.receipt.state != "submitted" || (l.receipt.thread_id.as_ref() == Some(&s.thread_id) && l.receipt.session_id.as_ref() == Some(&s.id))))
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory { pub proposals: Vec<Proposal>, pub reviewed_at: Option<u64> }
pub fn decode(value: serde_json::Value) -> Result<Inventory, String> {
    let data: Inventory = serde_json::from_value(value).map_err(|e| format!("Invalid proposal inventory: {e}"))?;
    let mut ids = std::collections::HashSet::new();
    if !data.proposals.iter().all(|p| p.valid() && ids.insert(p.id.clone())) { return Err("Invalid or duplicate proposal metadata; changes disabled".into()); }
    Ok(data)
}
pub struct Workspace {
    pub empty: empty::Inbox,
    pub visible: bool, pub data: Option<Inventory>, pub worker: Latest<Result<Inventory, String>>,
    pub selected: Option<String>, pub error: Option<String>, pub busy: bool,
    pub fresh: Option<std::time::Instant>, next_refresh: f64, query: TextEdit,
    pub(super) filter: &'static str, collapsed: std::collections::HashSet<String>, by_status: bool,
    pub(super) note: TextEdit, pub(super) details: bool,
    pub actions: crate::proposal_actions::Actions,
    pub link_error: Option<String>,
    link: Latest<Result<client::Session, String>>, pub(super) linking: bool,
    pub delivery: crate::proposal_delivery::Delivery,
    pub resolution: crate::proposal_resolution::Resolution,
}
impl Workspace {
    pub fn new(port: u16) -> Self { Self { empty: Default::default(), visible: false, data: None, worker: Latest::default(), selected: None, error: None, busy: false, fresh: None, next_refresh: 0.0, query: TextEdit::new(""), filter: "inbox", collapsed: Default::default(), by_status: false, note: TextEdit::new(""), details: false, actions: crate::proposal_actions::Actions::new(port), link_error: None, link: Latest::default(), linking: false, delivery: crate::proposal_delivery::Delivery::new(), resolution: crate::proposal_resolution::Resolution::new(port) } }
}
pub fn accept(s: &mut State, data: Inventory) {
    if !data.proposals.iter().any(|p| Some(&p.id) == s.proposals.selected.as_ref()) { s.proposals.selected = data.proposals.iter().find(|p| p.status == "inbox").or(data.proposals.first()).map(|p| p.id.clone()); s.proposals.note.clear(); s.proposals.details = false; }
    s.proposals.data = Some(data); s.proposals.error = None; s.proposals.fresh = Some(std::time::Instant::now());
}
fn confirmed_session(snapshot: client::Snapshot, project: &str, session: &Session, wall: u64) -> Result<client::Session, String> {
    if snapshot.health.as_deref() != Some("connected") || snapshot.last_success_at.is_none_or(|at| wall.saturating_sub(at) >= 75_000) { return Err("Fresh connected project inventory is required to open the linked session".into()); }
    let mut projects = snapshot.projects.into_iter().filter(|p| p.id == project && crate::identity::valid_id(&p.id));
    let p = projects.next().ok_or("Proposal project is not registered in fresh inventory")?;
    if projects.next().is_some() { return Err("Proposal project is ambiguous in inventory".into()); }
    let mut sessions = p.sessions.into_iter().filter(|s| s.id == session.id && s.thread_id.as_ref() == Some(&session.thread_id));
    let found = sessions.next().ok_or("Linked session/thread is not yet confirmed in fresh inventory. Refresh and inspect Discord; no conversation was synthesized.")?;
    if sessions.next().is_some() { return Err("Linked session is ambiguous in fresh inventory".into()); } Ok(found)
}
pub(super) fn open_session(s: &mut State) {
    if s.demo || s.proposals.linking || !s.chat_header.connected() { return; }
    let Some(p) = s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| Some(&p.id) == s.proposals.selected.as_ref())) else { return; };
    let Some(session) = p.session.clone() else { return; }; let project = p.project_id.clone();
    s.proposals.linking = true; s.proposals.link_error = None;
    s.proposals.link.request((s.port, project, session), |(port, project, session)| {
        let snapshot = serde_json::from_value(client::get(port, "/api/snapshot")?).map_err(|e| e.to_string())?;
        let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        confirmed_session(snapshot, &project, &session, wall)
    });
}
pub fn refresh(s: &mut State) {
    if s.demo || s.proposals.busy || !s.chat_header.connected() { return; }
    s.proposals.busy = true; s.proposals.worker.request(s.port, |port| client::get(port, "/api/proposals").and_then(decode));
}
pub fn open(s: &mut State, tx: &mut Tx) {
    crate::retention::close(s, tx);
    crate::reading::leave(s, tx); s.schedules.visible = false; s.proposals.visible = true;
    s.plugins.visible = false;
    refresh(s); tx.focus(if s.preferences.sidebar_hidden { "proposals-refresh" } else { "proposal-search" }, true);
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = crate::proposal_actions::poll(s, now);
    changed |= crate::proposal_delivery::poll(s);
    changed |= crate::proposal_resolution::poll(s, now);
    if let Some(result) = s.proposals.link.take() {
        s.proposals.linking = false; changed = true;
        match result { Ok(session) => crate::open_thread(s, session, tx), Err(error) => s.proposals.link_error = Some(error) }
    }
    if let Some(result) = s.proposals.worker.take() {
        s.proposals.busy = false; s.proposals.next_refresh = now + 15.0; changed = true;
        match result {
            Ok(data) => {
                let same_document = match &s.proposals.selected {
                    Some(id) => data.proposals.iter().any(|p| &p.id == id),
                    None => data.proposals.is_empty(),
                };
                if !same_document { tx.scroll_to_y("proposals-document", 0.0); }
                accept(s, data);
            }
            Err(e) => s.proposals.error = Some(e),
        }
    }
    changed |= empty::poll(s, tx);
    if s.proposals.visible && !s.demo {
        if !s.proposals.busy && now >= s.proposals.next_refresh { refresh(s); }
        tx.wake_after(std::time::Duration::from_secs(1));
    }
    changed
}
pub fn copy(s: &State, value: impl Into<String>) -> El { text(value.into()).selectable(true).font(TextStyle::new(12.0, 400.0).lh(21.0)).color(s.preferences.theme().text).w_full().wrap() }
fn matches(s: &State, p: &Proposal) -> bool {
    let project = s.projects.iter().find(|project| project.id == p.project_id).map_or(p.project_id.as_str(), |project| project.name.as_str());
    format!("{} {} {project}", p.title, p.summary).to_lowercase().contains(&s.proposals.query.text.trim().to_lowercase())
}
fn sidebar_font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.55) }
fn reset_tree(s: &mut State, tx: &mut Tx) {
    s.proposals.collapsed.clear(); tx.scroll_to_y("proposal-project-list", 0.0);
}
pub(super) fn select_filter(s: &mut State, filter: &'static str, tx: &mut Tx) {
    s.proposals.filter = filter; reset_tree(s, tx);
    if let Some(id) = s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| (filter == "all" || p.status == filter) && matches(s, p))).map(|p| p.id.clone()) { select(s, &id, tx); }
}
fn select(s: &mut State, id: &str, tx: &mut Tx) {
    if s.proposals.selected.as_deref() != Some(id) { s.proposals.selected = Some(id.into()); s.proposals.note.clear(); s.proposals.details = false; tx.scroll_to_y("proposals-document", 0.0); }
}
pub fn input_key(_: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    if !event.mods.cmd && !event.mods.alt && !event.mods.shift && matches!(&event.key, rune::Key::Text(value) if value == "/") {
        tx.focus("proposal-search", true); return true;
    }
    false
}
fn filter_tab(s: &State, key: &'static str, label: &str) -> El {
    let t = s.preferences.theme(); let active = s.proposals.filter == key;
    let color = if active { if s.preferences.mode == crate::appearance::Mode::Light { t.ink } else { crate::appearance::mix(t.accent, t.text, 0.75) } } else { t.muted };
    let mut copy = col().h(18.6).child(text(label).font(TextStyle::new(14.0, 520.0).lh(18.6)).color(color).group_color(t.text));
    if active { copy = copy.child(el().key("proposal-filter-underline").absolute(0.0, 28.8).w_full().h(2.0).fill(t.accent)); }
    el().key(format!("proposal-filter-{key}")).role("button").label(label).checked(active).focusable(true)
        .h(43.0).center().hover_group().focus_ring(2.0, 2.0, t.ink).child(copy)
        .on_press(move |s: &mut State, tx: &mut Tx| select_filter(s, key, tx))
}
pub(super) fn badge_colors(s: &State, status: &str) -> (rune::Color, rune::Color) {
    let t = s.preferences.theme();
    let (ink, base) = match status {
        "inbox" => (t.ink, t.accent), "progress" | "done" => (t.working, t.working),
        "snoozed" => (t.warning, t.warning), _ => return (t.subtle, t.row),
    };
    (ink, crate::appearance::mix(base, t.surface, 0.12))
}
fn light_cards(s: &State) -> crate::appearance::LightCards { s.preferences.light_cards() }
fn summary_preview(summary: &str) -> String {
    let mut preview = String::new();
    for (index, word) in summary.split_whitespace().enumerate() {
        if index == 8 || (index > 0 && preview.chars().count() + 1 + word.chars().count() > 48) {
            return format!("{}…", preview.trim_end_matches([',', ';', ':']));
        }
        if index > 0 { preview.push(' '); }
        preview.push_str(word);
        if word.ends_with(['.', '!', '?']) { break; }
    }
    preview
}
fn proposal_row(s: &State, p: &Proposal, last: bool, continues: bool) -> El {
    const HEIGHT: f32 = 72.0;
    let t = s.preferences.theme(); let selected = s.proposals.selected.as_ref() == Some(&p.id);
    let light = s.preferences.mode == crate::appearance::Mode::Light; let cards = light_cards(s);
    let id = p.id.clone(); let label = STATUSES.iter().find(|(key, _)| *key == p.status).map_or(p.status.as_str(), |(_, label)| *label);
    let subtitle = if s.proposals.by_status {
        s.projects.iter().find(|project| project.id == p.project_id).map_or(&p.project_id, |project| &project.name).clone()
    } else { summary_preview(&p.summary) };
    let mut body = row().key(format!("proposal-{id}")).role("button").label(format!("{} · {subtitle} · {label}", p.title)).help(&p.title).checked(selected)
        .focusable(true).focus_ring(2.0, 2.0, t.ink).hover_group().grow(1.0).min_w(0.0).h(HEIGHT).px(12.0).gap(6.0).center_y().radius(7.0)
        .fill(if selected { if light { cards.selection } else { t.row } } else { t.surface })
        .border(if selected && light { 1.0 } else { 0.0 }, cards.neutral_edge)
        .child(col().grow(1.0).min_w(0.0).gap(5.0)
            .child(text(&p.title).key(format!("proposal-row-title-{id}")).font(TextStyle::new(14.0, 700.0).lh(22.0))
                .color(t.text).w_full().truncate())
            .child(text(subtitle).key(format!("proposal-row-summary-{id}")).font(TextStyle::new(12.0, 440.0).lh(18.0)).color(t.subtle).w_full().truncate()));
    if !s.proposals.by_status && s.proposals.filter == "all" {
        let ink = badge_colors(s, &p.status).0;
        let glyph = match p.status.as_str() { "inbox" => "Inbox", "progress" => "CircleDashed", "snoozed" => "Clock3", "done" => "CircleCheck", _ => "CircleX" };
        body = body.child(row().key(format!("proposal-status-{id}")).gap(6.0).center_y()
            .child(shell::icon(s, glyph, 13.0, ink)).child(text(label).font(TextStyle::new(12.0, 460.0).lh(18.0)).color(ink)));
    }
    if selected {
        body = body.child(crate::accent_card::frame(format!("proposal-selection-{id}"), 7.0, t.surface.alpha(0.0), shell::thread_line(s, true).1)
            .absolute(0.0, 0.0).h_full().inert().a11y_hidden());
    }
    row().key(format!("proposal-row-{id}")).w_full().h(HEIGHT).child(shell::tree_branch(s, "proposal", &id, HEIGHT, selected, last, continues))
        .child(body.on_press(move |s: &mut State, tx: &mut Tx| select(s, &id, tx)))
}
fn visible_groups(s: &State) -> Vec<(String, String, Vec<&Proposal>)> {
    let w = &s.proposals;
    let Some(data) = &w.data else { return vec![]; };
    let groups: Vec<(String, String)> = if w.by_status {
        STATUSES.into_iter().filter(|(id, _)| *id != "all").map(|(id, label)| (id.into(), label.into())).collect()
    } else {
        let mut projects: Vec<_> = s.projects.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
        for p in &data.proposals { if !projects.iter().any(|(id, _)| id == &p.project_id) { projects.push((p.project_id.clone(), format!("Unregistered project {}", p.project_id))); } }
        projects
    };
    groups.into_iter().filter_map(|(id, name)| {
        let rows: Vec<_> = data.proposals.iter().filter(|p| {
            let key = if w.by_status { &p.status } else { &p.project_id };
            key == &id && (w.filter == "all" || p.status == w.filter) && matches(s, p)
        }).collect();
        (!rows.is_empty()).then_some((id, name, rows))
    }).collect()
}
pub(crate) fn options(s: &State) -> Vec<shell::SidebarOption> {
    let groups = visible_groups(s);
    let expand = !groups.is_empty() && groups.iter().all(|(id, _, _)| s.proposals.collapsed.contains(id));
    vec![shell::SidebarOption {
        key: "proposal-toggle-all", label: if expand { "Expand all" } else { "Collapse all" },
        icon: if expand { "ChevronsUpDown" } else { "ChevronsDownUp" }, enabled: !groups.is_empty(),
        run: |s, _| {
            let ids: Vec<_> = visible_groups(s).into_iter().map(|group| group.0).collect();
            if ids.iter().all(|id| s.proposals.collapsed.contains(id)) { s.proposals.collapsed.clear(); }
            else { s.proposals.collapsed.extend(ids); }
        },
    }, shell::SidebarOption {
        key: "proposal-grouping", label: if s.proposals.by_status { "Group by project" } else { "Group by status" }, icon: "Group", enabled: true,
        run: |s, tx| { s.proposals.by_status = !s.proposals.by_status; reset_tree(s, tx); },
    }]
}
pub fn sidebar(s: &State) -> El {
    let w = &s.proposals; let t = s.preferences.theme();
    let mut filters = row().key("proposal-filters").role("group").label("Filter proposals").w_full().gap(14.0);
    for (key, label) in STATUSES { filters = filters.child(filter_tab(s, key, label)); }
    let mut list = col().key("proposal-project-list").w_full().gap(4.0).pb(16.0);
    let groups = visible_groups(s); let empty = groups.is_empty();
    for (id, name, proposals) in groups {
        let collapsed = w.collapsed.contains(&id); let target = id.clone();
        let active = proposals.iter().position(|p| w.selected.as_ref() == Some(&p.id));
        let mut heading = row().key(format!("proposal-group-{id}")).role("button").label(format!("Toggle proposals for {name}"))
            .expanded(!collapsed).controls(format!("proposal-rows-{id}")).focusable(true).focus_ring(2.0, 1.0, t.ink)
            .w_full().min_h(50.0).px(2.0).py(12.0).gap(14.0).center_y().radius(7.0).hover_fill(t.row)
            .child(shell::icon(s, if collapsed { "ChevronRight" } else { "ChevronDown" }, 14.0, t.subtle))
            .child(text(name).font(TextStyle::new(15.0, 635.0).lh(24.0)).color(t.text).grow(1.0).min_w(0.0).truncate())
            .on_press(move |s: &mut State| { if !s.proposals.collapsed.remove(&target) { s.proposals.collapsed.insert(target.clone()); } });
        if !collapsed {
            let (width, ink) = shell::thread_line(s, active.is_some());
            heading = heading.child(el().key(format!("proposal-project-stem-{id}")).absolute(8.0, 37.0).size(width, 13.0).instant_changes().instant_entrances().transition(rune::Transition::none()).frame_motion(rune::Anim::INSTANT).fill(ink));
        }
        let mut group = col().key(format!("proposal-project-{id}")).w_full().child(heading);
        if !collapsed {
            let mut rows = col().key(format!("proposal-rows-{id}")).w_full().pl(9.0).pr(2.0).pb(9.0);
            for (i, p) in proposals.iter().enumerate() { rows = rows.child(proposal_row(s, p, i + 1 == proposals.len(), active.is_some_and(|end| i < end))); }
            group = group.child(rows);
        }
        list = list.child(group);
    }
    if empty {
        let narrowed = !w.query.text.is_empty() || w.filter != "inbox";
        let empty = if w.data.is_some() && narrowed {
            col().key("proposal-sidebar-empty").w_full().min_h(230.0).px(16.0).py(24.0).gap(17.0).center()
                .child(crate::shell::icon(s, "Lightbulb", 26.0, t.subtle))
                .child(text("No matching proposals").role("status").font(TextStyle::new(17.0, 500.0).lh(26.35)).color(t.text).wrap())
                .child(text("Try another search or filter.").font(sidebar_font(13.0)).color(t.muted).wrap())
                .child(el().key("proposal-back-to-inbox").role("button").label("Back to inbox").focusable(true).h(36.0).px(14.0).center().radius(8.0).fill(t.ink).focus_ring(2.0, 2.0, t.ink)
                    .child(text("Back to inbox").font(sidebar_font(12.0)).color(t.ground))
                    .on_press(|s: &mut State, tx: &mut Tx| { s.proposals.query.clear(); select_filter(s, "inbox", tx); tx.focus("proposal-search", true); }))
        } else {
            text(if w.busy && w.data.is_none() { "Loading proposals…" } else if w.data.is_none() { "Proposals unavailable. Connect and refresh." } else { "No proposals in this inbox." })
                .key("proposal-sidebar-empty").role("status").font(sidebar_font(13.0)).color(t.subtle).w_full().px(25.0).py(16.0).wrap()
        };
        list = list.child(empty);
    }
    let mut search = el().w_full().h(42.0)
        .child(text_input(&w.query, TextStyle::new(14.0, 450.0).lh(22.0)).key("proposal-search").label("Search projects or proposals").placeholder("Search projects or proposals…", t.muted)
            .single_line().w_full().h(42.0).pl(38.0).pr(35.0).py(10.0).fill(t.row).color(t.text).radius(9.0).focus_ring(2.0, 1.0, t.ink)
            .on_edit(|s: &mut State| &mut s.proposals.query).on_input_change(reset_tree)
            .on_input_key(|s: &mut State, event: &rune::KeyEvent, tx: &mut Tx| { if event.key == rune::Key::Escape { s.proposals.query.clear(); tx.blur(); true } else { false } }))
        .child(crate::shell::icon(s, "Search", 15.0, t.subtle).absolute(13.0, 13.0));
    search = search.child(if w.query.text.is_empty() {
        el().key("proposal-search-shortcut").role("button").label("Focus proposal search · /").focusable(true).pin(None, Some(10.0), Some(13.0), None).size(19.0, 20.6).radius(4.0).border(1.0, t.rule).center().focus_ring(2.0, 2.0, t.ink)
            .child(text("/").font(sidebar_font(12.0)).color(t.subtle)).on_press(|_: &mut State, tx: &mut Tx| tx.focus("proposal-search", true))
    } else {
        shell::sidebar_tool(s, "proposal-search-clear", "Clear proposal search", "X", false, |s, tx| { s.proposals.query.clear(); reset_tree(s, tx); tx.focus("proposal-search", true); }).size(24.0, 24.0).pin(None, Some(9.0), Some(10.0), None)
    });
    let mut sidebar = col().key("proposals-sidebar").role("navigation").label("Proposals").w(430.0).h_full().px(21.0).pt(23.0).fill(t.surface).radius(14.0).border(1.0, t.rule)
        .child(row().w_full().h(30.0).gap(4.0).center_y()
            .child(text("Proposals").font(TextStyle::new(20.0, 730.0).lh(25.0).tracking(-0.48)).color(t.text).grow(1.0))
            .child(shell::sidebar_tool(s, "proposal-sidebar-refresh", "Refresh proposals", "RefreshCw", true, |s, _| refresh(s))
                .disabled(w.busy || w.actions.busy || w.delivery.busy || !s.chat_header.connected()))
            .child(shell::options_button(s, shell::Popup::Proposals)))
        .child(el().h(16.0)).child(search).child(el().h(8.0)).child(filters.h(43.0)).child(el().h(9.0));
    if let Some(error) = &w.error {
        sidebar = sidebar.child(col().key("proposal-sidebar-error").role("alert").w_full().padding(14.0).my(16.0).gap(8.0).radius(8.0).border(1.0, t.rule)
            .child(text(error).font(TextStyle::new(11.0, 400.0).lh(20.9)).color(t.warning).w_full().wrap())
            .child(if w.data.is_some() { text("Showing the last successful snapshot. Refresh before making changes.").font(sidebar_font(10.0)).color(t.muted).w_full().wrap() } else { el() }));
    }
    sidebar.child(list.grow(1.0).min_h(0.0).scroll(ScrollSpec::default()))
        .child(row().key("proposal-review-stamp").w_full().pt(13.0).pb(16.0).gap(8.0).center_y()
            .child(shell::icon(s, "Clock3", 13.0, t.subtle))
            .child(text(w.data.as_ref().and_then(|d| d.reviewed_at).map_or("No discovery review yet".into(), |at| format!("Last review · {}", crate::regional::date_ms(at, true))))
                .font(TextStyle::new(12.0, 460.0).lh(18.0)).color(t.subtle).grow(1.0).min_w(0.0).wrap()))
}
pub fn view(s: &State) -> El {
    crate::proposal_ui::view(s)
}

#[cfg(test)] pub(crate) mod tests {
    use super::*;
    pub(crate) fn fixture() -> serde_json::Value { serde_json::json!({"proposals":[{
        "id":"22222222-2222-4222-8222-222222222222", "revision":"11111111-1111-4111-8111-111111111111", "projectId":"100000000000000100", "key":"synthetic",
        "title":"Native proposal café", "summary":"Full summary", "rationale":"Full rationale", "prompt":"Full starting prompt", "kind":"idea", "effort":"explore", "status":"inbox",
        "evidence":[{"label":"Code", "reference":"src/fixture.ts:17"}], "createdAt":1,"reviewedAt":2,"updatedAt":3,"snoozedUntil":null,"decisionReason":"Retained note","session":null,"launch":null
    }],"reviewedAt":2}) }
    fn sidebar_runtime(light: bool) -> rune::Runtime<State> {
        let mut s = crate::initial(); s.demo = true; s.replay_mode = false; s.proposals.visible = true;
        s.preferences = crate::appearance::Preferences { mode: if light { crate::appearance::Mode::Light } else { crate::appearance::Mode::Dark }, dark: crate::appearance::Dark::Charcoal, ..Default::default() };
        s.projects = ["ThreadDeck", "BeautifulData"].into_iter().enumerate().map(|(i, name)| client::Project { id: format!("1000000000000000{}0", i + 1), name: name.into(), sessions: vec![] }).collect();
        let base = fixture()["proposals"][0].clone();
        let values: Vec<_> = ["inbox", "progress", "snoozed", "inbox", "done", "dismissed"].into_iter().enumerate().map(|(i, status)| {
            let mut p = base.clone(); p["id"] = format!("{:08}-2222-4222-8222-222222222222", i + 2).into(); p["status"] = status.into();
            p["projectId"] = s.projects[i / 3].id.clone().into(); p["title"] = format!("Proposal {i} with a long Unicode café title for truncation").into(); p
        }).collect();
        accept(&mut s, decode(serde_json::json!({"proposals":values,"reviewedAt":2})).unwrap());
        let mut rt = rune::Runtime::new(s, |s, cx| el().w_full().h_full().child(sidebar(s)).child(shell::popup(s, cx.window_size())), (430.0, 878.0), rune::Env::new(!light, 1.0)); rt.frame(0.0); rt
    }
    fn click_sidebar(rt: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}")); rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(1.0 / 60.0);
    }
    #[test] fn sidebar_uses_electron_geometry_and_single_row_filters() {
        let rt = sidebar_runtime(false); let rect = |key: &str| rt.presented(key).unwrap().0;
        assert_eq!(rect("proposal-search"), [21.0, 69.0, 388.0, 42.0]);
        assert_eq!(rect("proposal-sidebar-refresh"), [345.0, 23.0, 30.0, 30.0]);
        assert_eq!(rect("proposal-options"), [379.0, 23.0, 30.0, 30.0]);
        for (key, _) in STATUSES {
            let bounds = rect(&format!("proposal-filter-{key}")); assert_eq!(bounds[1], 119.0); assert_eq!(bounds[3], 43.0);
            assert!(bounds[0] >= 21.0 && bounds[0] + bounds[2] <= 409.0, "{key}: {bounds:?}");
        }
        let group = rect("proposal-group-100000000000000010"); assert_eq!(group[1], 171.0); assert_eq!(group[3], 50.0);
        assert_eq!(rect("proposal-00000002-2222-4222-8222-222222222222")[3], 72.0);
    }
    #[test] fn proposal_status_labels_only_appear_for_mixed_statuses_in_both_modes() {
        for light in [false, true] {
            let mut rt = sidebar_runtime(light);
            assert!(rt.find("proposal-status-00000002-2222-4222-8222-222222222222").is_none());
            click_sidebar(&mut rt, "proposal-filter-all");
            let elements = rt.elements();
            for p in &rt.state.proposals.data.as_ref().unwrap().proposals {
                assert!(elements.iter().any(|e| e.key.as_deref() == Some(&format!("proposal-status-{}", p.id))));
                let label = STATUSES.iter().find(|(key, _)| *key == p.status).unwrap().1;
                let text = elements.iter().find(|e| e.text.as_deref() == Some(label) && e.text_style.as_ref().is_some_and(|style| style.size == 12.0)).unwrap();
                assert_eq!(text.text_color, Some(badge_colors(&rt.state, &p.status).0));
            }
            let group = elements.iter().find(|e| e.key.as_deref() == Some("proposal-project-100000000000000010")).unwrap();
            assert!(group.border_color.is_none());
            if light {
                let cards = light_cards(&rt.state);
                let selected = elements.iter().find(|e| e.key.as_deref() == Some("proposal-00000002-2222-4222-8222-222222222222")).unwrap();
                assert_eq!(selected.fill, cards.selection); assert_eq!(selected.border_color, Some(cards.neutral_edge));
            }
        }
    }
    #[test] fn grouping_and_collapse_keep_the_selected_proposal_without_mutating_it() {
        let mut rt = sidebar_runtime(false);
        click_sidebar(&mut rt, "proposal-filter-progress");
        let subtitle = "proposal-row-summary-00000003-2222-4222-8222-222222222222";
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some(subtitle) && e.text.as_deref() == Some("Full summary")));
        click_sidebar(&mut rt, "proposal-options"); click_sidebar(&mut rt, "proposal-toggle-all");
        assert!(rt.find(subtitle).is_none());
        click_sidebar(&mut rt, "proposal-options"); click_sidebar(&mut rt, "proposal-grouping");
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some(subtitle) && e.text.as_deref() == Some("ThreadDeck")));
        assert_eq!(rt.state.proposals.filter, "progress");
        assert_eq!(rt.state.proposals.selected.as_deref(), Some("00000003-2222-4222-8222-222222222222"));
        assert_eq!(rt.state.proposals.data.as_ref().unwrap().proposals.len(), 6);
        assert!(rt.state.composer.outgoing.is_empty()); assert!(!rt.state.proposals.actions.busy);
    }
    #[test] fn collapsed_proposal_groups_restore_stationary_connectors() {
        let mut rt = sidebar_runtime(false); click_sidebar(&mut rt, "proposal-filter-all");
        for _ in 0..20 { rt.frame(1.0 / 60.0); }
        let key = "proposal-elbow-00000002-2222-4222-8222-222222222222";
        let before = rt.presented(key).unwrap().0;
        click_sidebar(&mut rt, "proposal-group-100000000000000010");
        click_sidebar(&mut rt, "proposal-group-100000000000000010");
        for _ in 0..20 {
            assert_eq!(rt.presented(key).unwrap().0, before);
            // Other groups may reflow vertically, as Electron's collapse does.
            // Their connectors must never fly horizontally or change shape.
            // Inspector targets round to hundredths; layout retains 1/64px.
            for e in rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|key| key.starts_with("proposal-elbow-"))) {
                for index in [0, 2, 3] { assert!((e.rect[index] - e.target[index]).abs() < 0.01, "{:?}: {:?} -> {:?}", e.key, e.rect, e.target); }
            }
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn preserves_full_contract_and_rejects_unknown_or_duplicate_records() {
        let p = decode(fixture()).unwrap().proposals.remove(0);
        assert_eq!(p.evidence[0].reference, "src/fixture.ts:17"); assert_eq!(p.prompt, "Full starting prompt"); assert!(!p.pending());
        let mut bad = fixture(); bad["proposals"][0]["status"] = "complete".into(); assert!(decode(bad).is_err());
        let mut bad = fixture(); bad["proposals"][0]["revision"] = "invalid".into(); assert!(decode(bad).is_err());
        let mut bad = fixture(); let p = bad["proposals"][0].clone(); bad["proposals"].as_array_mut().unwrap().push(p); assert!(decode(bad).is_err());
    }
    #[test] fn guarded_launch_preserves_approach_prompt_and_receipt_identity() {
        let mut value = fixture(); let p = &mut value["proposals"][0];
        p["launch"] = serde_json::json!({"id":"11111111-1111-4111-8111-111111111111","proposalId":p["id"],"prompt":"Reviewed prompt","approach":"investigate","receipt":{"id":"11111111-1111-4111-8111-111111111111","state":"unknown","messageIds":[],"updatedAt":3},"createdAt":2,"resolvedAt":null});
        let p = decode(value.clone()).unwrap().proposals.remove(0); assert!(p.pending()); assert_eq!(p.launch.unwrap().prompt, "Reviewed prompt");
        let mut submitted = value.clone();
        submitted["proposals"][0]["session"] = serde_json::json!({"id":"ses_expected","threadId":"1580548865910898688"});
        submitted["proposals"][0]["launch"]["receipt"]["state"] = "submitted".into();
        submitted["proposals"][0]["launch"]["receipt"]["threadId"] = "1580548865910898688".into();
        submitted["proposals"][0]["launch"]["receipt"]["sessionId"] = "ses_different".into();
        assert!(decode(submitted.clone()).is_err());
        submitted["proposals"][0]["launch"]["receipt"]["sessionId"] = "ses_expected".into();
        assert!(!decode(submitted).unwrap().proposals[0].pending());
        value["proposals"][0]["launch"]["receipt"]["id"] = uuid::Uuid::new_v4().to_string().into(); assert!(decode(value).is_err());
    }
    #[test] fn evidence_renders_inert_in_dark_light_and_hidden_sidebar_without_sending() {
        for (light, hidden) in [(false, false), (true, false), (false, true)] {
            let mut s = crate::initial(); s.demo = true; s.proposals.visible = true; s.proposals.data = Some(decode(fixture()).unwrap());
            s.proposals.selected = s.proposals.data.as_ref().unwrap().proposals.first().map(|p| p.id.clone());
            s.preferences.sidebar_hidden = hidden;
            if light { s.preferences.mode = crate::appearance::Mode::Light; }
            let mut rt = rune::Runtime::new(s, |s, _| if s.preferences.sidebar_hidden { view(s) } else { row().w_full().h_full().child(sidebar(s)).child(view(s)) }, (1080.0, 800.0), rune::Env::new(!light, 1.0));
            for _ in 0..3 { rt.frame(0.016); }
            for key in ["proposal-title", "proposal-rationale", "proposal-evidence-0", "proposal-instruction"] { assert!(rt.find(key).is_some(), "{key}"); }
            assert_eq!(rt.find("proposals-sidebar").is_some(), !hidden, "a hidden sidebar must not be duplicated inside the evidence document");
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test] fn only_safe_http_evidence_has_a_keyboard_link_without_fetching() {
        let mut s = crate::initial(); s.demo = true; s.proposals.visible = true;
        let mut data = fixture(); data["proposals"][0]["evidence"] = serde_json::json!([
            {"label":"HTTP", "reference":"http://example.com/evidence?q=caf%C3%A9"},
            {"label":"HTTPS", "reference":"https://example.com/evidence#L17"},
            {"label":"Code", "reference":"src/code.ts:17"},
            {"label":"Script", "reference":"javascript:alert(1)"},
            {"label":"Credentials", "reference":"https://user:secret@example.com"},
            {"label":"Local file", "reference":"file:///C:/private.txt"},
            {"label":"Control characters", "reference":"https://example.com/\npath"}]);
        s.proposals.data = Some(decode(data).unwrap()); s.proposals.selected = Some("22222222-2222-4222-8222-222222222222".into());
        let mut rt = rune::Runtime::new(s, |s, _| view(s), (1080.0, 800.0), rune::Env::new(true, 1.0));
        for _ in 0..3 { rt.frame(0.016); }
        for i in 0..7 { assert!(rt.find(&format!("proposal-evidence-{i}")).is_some()); assert_eq!(rt.find(&format!("proposal-evidence-link-{i}")).is_some(), i < 2); }
        assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn session_navigation_requires_a_fresh_unique_exact_registered_project_match() {
        let project = "100000000000000100"; let thread = "1580548865910898688";
        let session = Session { id: "ses_fixture".into(), thread_id: thread.into() };
        let value = serde_json::json!({"health":"connected","lastSuccessAt":1000,"projects":[{"id":project,"name":"Fixture","sessions":[{"id":"ses_fixture","threadId":thread,"title":"Confirmed title","status":"idle"}]}]});
        let decode = |v| serde_json::from_value::<client::Snapshot>(v).unwrap();
        assert_eq!(confirmed_session(decode(value.clone()), project, &session, 2000).unwrap().title, "Confirmed title");
        assert!(confirmed_session(decode(value.clone()), project, &session, 76000).is_err());
        for (key, bad) in [("health", serde_json::json!("stale")), ("lastSuccessAt", serde_json::Value::Null)] {
            let mut v = value.clone(); v[key] = bad; assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
        }
        let mut v = value.clone(); v["projects"][0]["sessions"][0]["id"] = "ses_different".into(); assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
        let mut v = value.clone(); v["projects"][0]["sessions"][0]["threadId"] = "1580548865910898689".into(); assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
        let mut v = value.clone(); v["projects"][0]["id"] = "100000000000000101".into(); assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
        let mut v = value.clone(); let duplicate = v["projects"][0].clone(); v["projects"].as_array_mut().unwrap().push(duplicate); assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
        let mut v = value; let duplicate = v["projects"][0]["sessions"][0].clone(); v["projects"][0]["sessions"].as_array_mut().unwrap().push(duplicate); assert!(confirmed_session(decode(v), project, &session, 2000).is_err());
    }
}
