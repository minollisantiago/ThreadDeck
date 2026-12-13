//! Published proposal evidence. Reading never launches or changes decisions.
use crate::{State, client, session_controls::button};
use rune::{El, Latest, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use serde::Deserialize;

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
    pub visible: bool, pub data: Option<Inventory>, pub worker: Latest<Result<Inventory, String>>,
    pub selected: Option<String>, pub error: Option<String>, pub busy: bool,
    pub fresh: Option<std::time::Instant>, next_refresh: f64, query: TextEdit,
    filter: &'static str, collapsed: std::collections::HashSet<String>,
    pub actions: crate::proposal_actions::Actions,
    pub link_error: Option<String>,
    link: Latest<Result<client::Session, String>>, linking: bool,
    pub delivery: crate::proposal_delivery::Delivery,
    pub resolution: crate::proposal_resolution::Resolution,
}
impl Workspace {
    pub fn new(port: u16) -> Self { Self { visible: false, data: None, worker: Latest::default(), selected: None, error: None, busy: false, fresh: None, next_refresh: 0.0, query: TextEdit::new(""), filter: "inbox", collapsed: Default::default(), actions: crate::proposal_actions::Actions::new(port), link_error: None, link: Latest::default(), linking: false, delivery: crate::proposal_delivery::Delivery::new(), resolution: crate::proposal_resolution::Resolution::new(port) } }
}
pub fn accept(s: &mut State, data: Inventory) {
    if !data.proposals.iter().any(|p| Some(&p.id) == s.proposals.selected.as_ref()) { s.proposals.selected = data.proposals.iter().find(|p| p.status == "inbox").or(data.proposals.first()).map(|p| p.id.clone()); }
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
fn open_session(s: &mut State) {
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
                accept(s, data);
            }
            Err(e) => s.proposals.error = Some(e),
        }
    }
    if s.proposals.visible && !s.demo {
        if !s.proposals.busy && now >= s.proposals.next_refresh { refresh(s); }
        tx.wake_after(std::time::Duration::from_secs(1));
    }
    changed
}
pub fn copy(s: &State, value: impl Into<String>) -> El { text(value.into()).selectable(true).font(TextStyle::new(12.0, 400.0).lh(21.0)).color(s.preferences.theme().text).w_full().wrap() }
fn date(ms: u64) -> String { i64::try_from(ms).ok().and_then(chrono::DateTime::from_timestamp_millis).map(|d| d.with_timezone(&chrono::Local).format("%a, %b %-d %Y · %H:%M %Z").to_string()).unwrap_or_else(|| format!("Time unavailable ({ms})")) }
fn matches(s: &State, p: &Proposal) -> bool {
    let project = s.projects.iter().find(|project| project.id == p.project_id).map_or(p.project_id.as_str(), |project| project.name.as_str());
    format!("{} {} {project}", p.title, p.summary).to_lowercase().contains(&s.proposals.query.text.trim().to_lowercase())
}
fn evidence(s: &State, index: usize, e: &Evidence) -> El {
    let reference = copy(s, &e.reference);
    let reference = if let Some(url) = crate::rich_text::safe_link(&e.reference).filter(|_| !e.reference.chars().any(char::is_control)) {
        // No fetch, embedded browser, shell command or custom protocol. Only an
        // explicit keyboard/pointer activation may open the validated HTTP URL.
        let target = url.to_string();
        rune::el().key(format!("proposal-evidence-link-{index}")).role("link").label(format!("Open {} in browser: {}", e.label, e.reference))
            .focusable(true).focus_ring(2.0, 2.0, s.preferences.theme().ink).w_full().padding(4.0)
            .child(reference.color(s.preferences.theme().ink))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.proposals.link_error = None;
                if let Err(error) = tx.open_url_then(&target, |s: &mut State, result, _| {
                    if let Err(error) = result { s.proposals.link_error = Some(format!("Could not open evidence link: {error}")); }
                }) { s.proposals.link_error = Some(format!("Could not open evidence link: {error}")); }
            })
    } else { reference };
    col().key(format!("proposal-evidence-{index}")).w_full().gap(4.0).child(copy(s, &e.label)).child(reference)
}
fn sidebar_font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.55) }
fn select_filter(s: &mut State, filter: &'static str) {
    s.proposals.filter = filter;
    if let Some(p) = s.proposals.data.as_ref().and_then(|d| d.proposals.iter().find(|p| (filter == "all" || p.status == filter) && matches(s, p))) { s.proposals.selected = Some(p.id.clone()); }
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
    let mut copy = col().h(18.6).child(text(label).font(sidebar_font(12.0)).color(color).group_color(t.text));
    if active { copy = copy.child(el().key("proposal-filter-underline").absolute(0.0, 23.6).w_full().h(2.0).fill(t.accent)); }
    el().key(format!("proposal-filter-{key}")).role("button").label(label).checked(active).focusable(true)
        .h(40.0).px(5.0).pb(2.0).center().hover_group().focus_ring(2.0, 2.0, t.ink).child(copy)
        .on_press(move |s: &mut State| select_filter(s, key))
}
fn badge_colors(s: &State, status: &str) -> (rune::Color, rune::Color) {
    let t = s.preferences.theme();
    let (ink, base) = match status {
        "inbox" => (t.ink, t.accent), "progress" | "done" => (t.working, t.working),
        "snoozed" => (t.warning, t.warning), _ => return (t.subtle, t.row),
    };
    (ink, crate::appearance::mix(base, t.surface, 0.12))
}
struct LightCards { edge: rune::Color, neutral: rune::Color, neutral_ink: rune::Color, neutral_edge: rune::Color, selection: rune::Color, selection_ink: rune::Color }
fn light_cards(s: &State) -> LightCards {
    use crate::appearance::{Light, Palette, hex};
    // Exact lifted-surface tokens from src/light-card-contrast.css. These are
    // proposal-sidebar paint only, not a change to other workspaces' styling.
    let [edge, neutral, neutral_ink, neutral_edge] = match s.preferences.light {
        Light::Original => ["#c9c2d2", "#e6e1ed", "#51465e", "#a698b5"],
        Light::Porcelain => ["#bdc6d0", "#e1e6ec", "#354253", "#929eac"],
        Light::Paper => ["#c7bcaa", "#e9e0cf", "#514536", "#aa977b"],
        Light::Slate => ["#a4b7ca", "#dce6f1", "#30465e", "#8ba0b7"],
    }.map(hex);
    let [selection_ink, selection] = match s.preferences.palette {
        Palette::Pink => ["#92294f", "#f8dce7"], Palette::Lavender => ["#6235a0", "#e9dff8"],
        Palette::Blue => ["#075d89", "#dceef9"], Palette::Green => ["#21613c", "#dcf0e2"], Palette::Peach => ["#91401a", "#fae6d6"],
    }.map(hex);
    LightCards { edge, neutral, neutral_ink, neutral_edge, selection, selection_ink }
}
fn proposal_row(s: &State, p: &Proposal, last: bool) -> El {
    let t = s.preferences.theme(); let selected = s.proposals.selected.as_ref() == Some(&p.id);
    let light = s.preferences.mode == crate::appearance::Mode::Light; let cards = light_cards(s);
    let id = p.id.clone(); let label = STATUSES.iter().find(|(key, _)| *key == p.status).map_or(p.status.as_str(), |(_, label)| *label);
    let (ink, fill) = badge_colors(s, &p.status);
    let badge = row().key(format!("proposal-status-{}", p.id)).gap(4.0).px(7.0).py(4.0).center_y().radius(9.0).fill(fill)
        .child(el().size(4.0, 4.0).radius(2.0).fill(ink).a11y_hidden())
        .child(text(label).font(TextStyle::new(9.0, 500.0).lh(12.6)).color(ink));
    let connector = t.subtle.alpha(0.4);
    let mut branch = el().key(format!("proposal-branch-{}", p.id)).w(20.0).h(46.0).instant_changes().instant_entrances().transition(rune::Transition::none())
        .child(el().key(format!("proposal-elbow-{}", p.id)).absolute(-2.0, 0.0).size(22.0, 23.0).frame_motion(rune::Anim::INSTANT).transition(rune::Transition::none())
            .border_sides([0.0, 0.0, 2.0, 2.0], connector).corners([0.0, 0.0, 0.0, 5.0]));
    if !last { branch = branch.child(el().key(format!("proposal-stem-{}", p.id)).absolute(-2.0, 23.0).size(2.0, 23.0).fill(connector)); }
    row().key(format!("proposal-row-{}", p.id)).w_full().h(46.0).child(branch)
        .child(row().key(format!("proposal-{}", p.id)).role("button").label(format!("{} · {label}", p.title)).help(&p.title).checked(selected)
            .focusable(true).focus_ring(2.0, 2.0, t.ink).hover_group().grow(1.0).min_w(0.0).h(46.0).px(6.0).gap(6.0).center_y().radius(7.0)
            .fill(if selected { if light { cards.selection } else { t.row } } else { t.surface })
            .border(if selected && light { 1.0 } else { 0.0 }, cards.neutral_edge)
            .child(el().grow(1.0).min_w(0.0).pl(6.0).child(text(&p.title).key(format!("proposal-row-title-{}", p.id)).font(TextStyle::new(12.0, 400.0).lh(19.8))
                .color(if selected && light { t.text } else { crate::appearance::mix(t.muted, t.ground, 0.86) }).group_color(t.text).w_full().truncate()))
            .child(badge)
            .child(el().absolute(0.0, 13.0).size(3.0, 20.0).radius(2.0).fill(if selected { if light { cards.selection_ink } else { t.accent } } else { rune::Color::TRANSPARENT }).a11y_hidden())
            .on_press(move |s: &mut State| s.proposals.selected = Some(id.clone())))
}
pub fn sidebar(s: &State) -> El {
    let w = &s.proposals; let t = s.preferences.theme();
    let light = s.preferences.mode == crate::appearance::Mode::Light; let cards = light_cards(s);
    let known: Vec<_> = w.data.as_ref().map_or_else(Vec::new, |d| d.proposals.iter().filter(|p| s.projects.iter().any(|project| project.id == p.project_id)).collect());
    let inbox = w.data.as_ref().map(|_| known.iter().filter(|p| p.status == "inbox").count());
    let progress = w.data.as_ref().map(|_| known.iter().filter(|p| p.status == "progress").count());
    let projects = w.data.as_ref().map(|_| known.iter().map(|p| &p.project_id).collect::<std::collections::HashSet<_>>().len());
    let mut filters = row().key("proposal-filters").role("group").label("Filter proposals").w_full().gap(8.0);
    for (key, label) in STATUSES { filters = filters.child(filter_tab(s, key, label)); }
    let mut list = col().key("proposal-project-list").w_full().gap(12.0).pb(16.0); let mut count = 0; let mut group_count = 0;
    if let Some(data) = &w.data {
        let mut projects: Vec<_> = s.projects.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
        for p in &data.proposals { if !projects.iter().any(|(id, _)| id == &p.project_id) { projects.push((p.project_id.clone(), format!("Unregistered project {}", p.project_id))); } }
        for (id, name) in projects {
            let proposals: Vec<_> = data.proposals.iter().filter(|p| p.project_id == id && (w.filter == "all" || p.status == w.filter) && matches(s, p)).collect();
            if proposals.is_empty() { continue; } count += proposals.len(); group_count += 1;
            let collapsed = w.collapsed.contains(&id); let target = id.clone();
            let total = format!("{} {}", proposals.len(), if proposals.len() == 1 { "proposal" } else { "proposals" });
            let heading = row().key(format!("proposal-group-{id}")).role("button").label(format!("Toggle proposals for {name}"))
                .expanded(!collapsed).controls(format!("proposal-rows-{id}")).focusable(true).focus_ring(2.0, 1.0, t.ink)
                .w_full().min_h(52.0).px(14.0).py(14.0).gap(7.0).center_y().radius(15.0)
                .child(crate::shell::icon(s, if collapsed { "ChevronRight" } else { "ChevronDown" }, 14.0, t.subtle))
                .child(crate::shell::icon(s, "Hash", 18.0, t.subtle))
                .child(text(name).font(TextStyle::new(14.0, 600.0).lh(21.7)).color(t.text).grow(1.0).min_w(0.0).self_start().truncate())
                .child(el().min_w(total.len() as f32 * 7.0 + 14.0).px(7.0).py(2.0).center().radius(10.0).fill(if light { cards.neutral } else { t.row })
                    .border(if light { 1.0 } else { 0.0 }, cards.neutral_edge)
                    .child(text(total).font(TextStyle::new(11.0, 400.0).lh(20.0)).color(if light { cards.neutral_ink } else { t.subtle })))
                .on_press(move |s: &mut State| { if !s.proposals.collapsed.remove(&target) { s.proposals.collapsed.insert(target.clone()); } });
            // Rune borders are paint-only; reserve CSS's 1px border-box inset
            // explicitly for light cards, without changing dark row geometry.
            let mut group = col().key(format!("proposal-project-{id}")).w_full().padding(if light { 1.0 } else { 0.0 }).radius(15.0)
                .border(if light { 1.0 } else { 0.0 }, cards.edge).child(heading);
            if !collapsed {
                let mut rows = col().key(format!("proposal-rows-{id}")).w_full().pl(44.0).pr(14.0).pb(16.0);
                for (index, p) in proposals.iter().enumerate() { rows = rows.child(proposal_row(s, p, index + 1 == proposals.len())); }
                group = group.child(rows);
            }
            list = list.child(group);
        }
    }
    if count == 0 {
        let narrowed = !w.query.text.is_empty() || w.filter != "inbox";
        let empty = if w.data.is_some() && narrowed {
            col().key("proposal-sidebar-empty").w_full().min_h(230.0).px(16.0).py(24.0).gap(17.0).center()
                .child(crate::shell::icon(s, "Lightbulb", 26.0, t.subtle))
                .child(text("No matching proposals").role("status").font(TextStyle::new(17.0, 500.0).lh(26.35)).color(t.text).wrap())
                .child(text("Try another search or filter.").font(sidebar_font(13.0)).color(t.muted).wrap())
                .child(el().key("proposal-back-to-inbox").role("button").label("Back to inbox").focusable(true).h(36.0).px(14.0).center().radius(8.0).fill(t.ink).focus_ring(2.0, 2.0, t.ink)
                    .child(text("Back to inbox").font(sidebar_font(12.0)).color(t.ground))
                    .on_press(|s: &mut State, tx: &mut Tx| { s.proposals.query.clear(); select_filter(s, "inbox"); tx.focus("proposal-search", true); }))
        } else {
            text(if w.busy && w.data.is_none() { "Loading proposals…" } else if w.data.is_none() { "Proposals unavailable. Connect and refresh." } else { "No proposals in this inbox." })
                .key("proposal-sidebar-empty").role("status").font(sidebar_font(13.0)).color(t.subtle).w_full().px(25.0).py(16.0).wrap()
        };
        list = list.child(empty);
    }
    let mut search = el().w_full().h(40.0)
        .child(text_input(&w.query, sidebar_font(13.0)).key("proposal-search").label("Search projects or proposals").placeholder("Search projects or proposals…", t.muted)
            .single_line().w_full().h(40.0).pl(38.0).pr(35.0).py(8.0).fill(t.surface).color(t.text).radius(8.0)
            .border(if light && s.preferences.light == crate::appearance::Light::Original { 0.0 } else { 1.0 }, t.rule).focus_ring(2.0, 1.0, t.ink)
            .on_edit(|s: &mut State| &mut s.proposals.query)
            .on_input_key(|s: &mut State, event: &rune::KeyEvent, tx: &mut Tx| { if event.key == rune::Key::Escape { s.proposals.query.clear(); tx.blur(); true } else { false } }))
        .child(crate::shell::icon(s, "Search", 15.0, t.subtle).absolute(13.0, 13.0));
    search = search.child(if w.query.text.is_empty() {
        el().key("proposal-search-shortcut").role("button").label("Focus proposal search · /").focusable(true).absolute(365.0, 10.0).size(19.0, 20.6).radius(4.0).border(1.0, t.rule).center().focus_ring(2.0, 2.0, t.ink)
            .child(text("/").font(sidebar_font(12.0)).color(t.subtle)).on_press(|_: &mut State, tx: &mut Tx| tx.focus("proposal-search", true))
    } else {
        crate::shell::sidebar_tool(s, "proposal-search-clear", "Clear proposal search", "X", false, |s, tx| { s.proposals.query.clear(); tx.focus("proposal-search", true); }).size(24.0, 24.0).absolute(365.0, 8.0)
    });
    let mut sidebar = col().key("proposals-sidebar").role("navigation").label("Proposal projects").w(430.0).h_full().px(17.0).pt(23.0).fill(t.surface).radius(14.0).border(1.0, t.rule)
        .child(text("Proposals").font(TextStyle::new(20.0, 600.0).lh(25.0).tracking(-1.3)).color(t.text)).child(el().h(24.0))
        .child(row().w_full().h(30.0).gap(6.0).center_y()
            .child(crate::shell::summary_pill(s, inbox, "inbox", "input"))
            .child(crate::shell::summary_pill(s, progress, "in progress", "working"))
            .child(crate::shell::summary_pill(s, projects, "projects", "unread"))
            .child(el().grow(1.0)).child(crate::shell::sidebar_tool(s, "proposal-sidebar-refresh", "Refresh proposals", "RefreshCw", true, |s, _| refresh(s))
                .disabled(w.busy || w.actions.busy || w.delivery.busy || !s.chat_header.connected())))
        .child(el().h(16.0)).child(search).child(el().h(8.0)).child(filters.h(40.0)).child(el().h(18.0));
    if let Some(error) = &w.error {
        sidebar = sidebar.child(col().key("proposal-sidebar-error").role("alert").w_full().padding(14.0).my(16.0).gap(8.0).radius(8.0).border(1.0, t.rule)
            .child(text(error).font(TextStyle::new(11.0, 400.0).lh(20.9)).color(t.warning).w_full().wrap())
            .child(if w.data.is_some() { text("Showing the last successful snapshot. Refresh before making changes.").font(sidebar_font(10.0)).color(t.muted).w_full().wrap() } else { el() }));
    }
    sidebar.child(row().key("proposal-caption").w_full().px(2.0).h(17.05).center_y()
            .child(text(format!("PROJECTS  {group_count:02}")).font(sidebar_font(11.0).tracking(1.4)).color(t.subtle).grow(1.0))
            .child(text(format!("{count} PROPOSALS")).font(sidebar_font(11.0)).color(t.subtle)))
        .child(el().h(10.0)).child(list.grow(1.0).min_h(0.0).scroll(ScrollSpec::default()))
        .child(row().key("proposal-review-stamp").w_full().pt(12.0).pb(16.0).gap(6.0).center_y()
            .child(crate::shell::icon(s, "Clock3", 11.0, t.subtle))
            .child(text(w.data.as_ref().and_then(|d| d.reviewed_at).map_or("No discovery review yet".into(), |at| format!("Last review {}", date(at))))
                .font(sidebar_font(9.0)).color(t.subtle).grow(1.0).min_w(0.0).wrap()))
}
pub fn view(s: &State) -> El {
    let w = &s.proposals; let t = s.preferences.theme();
    let mut body = col().key("proposals-document").w_full().grow(1.0).min_h(0.0).padding(24.0).gap(16.0).scroll(ScrollSpec::default());
    if w.resolution.visible() { body = body.child(crate::proposal_resolution::view(s)); }
    body = body.child(crate::proposal_actions::status(s));
    if let Some(error) = &w.link_error { body = body.child(copy(s, error).key("proposal-link-error").role("alert").color(t.danger)); }
    if let Some(error) = &w.delivery.error { body = body.child(copy(s, error).key("proposal-delivery-error").role("alert").color(t.danger)); }
    if !s.chat_header.connected() { body = body.child(copy(s, "Connect the local bridge to load proposals. Displayed evidence may be stale.").role("status")); }
    if let Some(error) = &w.error { body = body.child(copy(s, format!("Proposals unavailable: {error}. Displayed inventory may be stale; refresh before deciding.")).key("proposals-error").role("alert").color(t.danger)); }
    if let Some(p) = w.data.as_ref().and_then(|d| d.proposals.iter().find(|p| Some(&p.id) == w.selected.as_ref())) {
        let project = s.projects.iter().find(|project| project.id == p.project_id);
        if p.pending() { body = body.child(button(s, "proposal-check-delivery", "Check delivery status (never relaunch)", |s, _| crate::proposal_delivery::check(s)).disabled(w.delivery.busy || w.actions.busy || !s.chat_header.connected())); }
        if crate::proposal_resolution::eligible(p) { body = body.child(button(s, "proposal-resolve", "Review resolving backend delivery guard…", |s, _| crate::proposal_resolution::begin(s)).disabled(!crate::proposal_actions::writable(s) || w.actions.busy || project.is_none())); }
        body = body.child(copy(s, format!("PROPOSAL · {} · Reviewed {}", p.status, date(p.reviewed_at))))
            .child(copy(s, &p.title).key("proposal-title").font(TextStyle::new(20.0, 500.0)))
            .child(copy(s, &p.summary).key("proposal-summary"))
            .child(copy(s, format!("Project: {}\nKind: {} · Effort: {}", project.map_or(p.project_id.as_str(), |p| p.name.as_str()), p.kind, p.effort)));
        if project.is_none() { body = body.child(copy(s, "This project is not in connected inventory. Session launch must remain disabled.").role("alert")); }
        if p.status == "snoozed" { body = body.child(copy(s, format!("Snoozed until {}. Returns to inbox automatically.", p.snoozed_until.map_or("Time unavailable".into(), date))).key("proposal-snooze")); }
        if p.status == "done" { body = body.child(copy(s, "Marked done by you, not inferred from agent activity.")); }
        if !p.decision_reason.is_empty() { body = body.child(copy(s, format!("Decision note: {}", p.decision_reason)).key("proposal-decision")); }
        body = body.child(copy(s, "Why consider this?").font(TextStyle::new(14.0, 500.0))).child(copy(s, &p.rationale).key("proposal-rationale"))
            .child(copy(s, "Evidence and starting points").font(TextStyle::new(14.0, 500.0)));
        for (i, item) in p.evidence.iter().enumerate() { body = body.child(evidence(s, i, item)); }
        body = body.child(copy(s, if p.kind == "idea" { "A product exploration, not a validated requirement." } else { "Verify the cited evidence before changing code; an opportunity is not necessarily a confirmed defect." }).color(t.subtle))
            .child(copy(s, "Starting / submitted prompt").font(TextStyle::new(14.0, 500.0)))
            .child(copy(s, p.launch.as_ref().filter(|l| l.resolved_at.is_none()).map_or(p.prompt.as_str(), |l| l.prompt.as_str())).key("proposal-instruction"));
        if let Some(l) = &p.launch {
            body = body.child(copy(s, format!("Launch {} · {} · {}\nCreated {} · Resolved: {}\nReceipt updated {} · {} published messages", l.id, l.approach, l.receipt.state, date(l.created_at), l.resolved_at.map_or("Not resolved".into(), date), date(l.receipt.updated_at), l.receipt.message_ids.len())).key("proposal-delivery"));
            if let Some(error) = &l.receipt.error { body = body.child(copy(s, error).role("alert").color(t.danger)); }
            if p.pending() { body = body.child(copy(s, "Delivery is guarded. Do not start duplicate work. Inspect Discord and reconcile before resolving uncertainty.").role("status")); }
        }
        if let Some(session) = &p.session { body = body.child(copy(s, format!("Linked session: {}\nThread: {}\nContinue this conversation instead of starting duplicate work.", session.id, session.thread_id)).key("proposal-session"))
            .child(button(s, "proposal-open-session", "Open verified linked session", |s, _| open_session(s)).disabled(w.linking || !s.chat_header.connected() || project.is_none())); }
        let disabled = !crate::proposal_actions::writable(s) || w.actions.locked() || p.pending() || project.is_none();
        let mut actions = row().w_full().gap(8.0).wrap();
        if p.status == "inbox" && p.session.is_none() { actions = actions.child(button(s, "proposal-start-session", "Review starting session…", |s, tx| crate::proposal_launch::begin(s, tx)).disabled(disabled)); }
        for (status, label) in if p.status == "inbox" { vec![("snoozed", "Snooze for 24 hours…"), ("dismissed", "Dismiss proposal…")] } else if p.status == "progress" { vec![("done", "Mark done…")] } else { vec![("inbox", "Return to inbox…")] } {
            actions = actions.child(button(s, &format!("proposal-decide-{status}"), label, move |s, tx| crate::proposal_actions::begin(s, status, tx)).disabled(disabled));
        }
        body = body.child(actions);
        body = body.child(copy(s, format!("Created {} · Updated {}\nProposal {} · revision {}", date(p.created_at), date(p.updated_at), p.id, p.revision)).color(t.subtle));
    } else { body = body.child(copy(s, "Select a proposal to review its full evidence and starting prompt. Reading never starts an agent.").role("status")); }
    col().key("proposals-workspace").grow(1.0).min_w(0.0).h_full().fill(t.surface).radius(14.0).border(1.0, t.rule)
        .child(row().w_full().padding(16.0).gap(8.0).wrap().child(copy(s, "Project proposals").font(TextStyle::new(16.0, 500.0)).grow(1.0))
            .child(button(s, "proposals-refresh", "Refresh proposals", |s, _| refresh(s)).disabled(w.busy || !s.chat_header.connected()))
            .child(button(s, "proposals-close", "Return to conversation", |s, tx| { s.proposals.visible = false; crate::reading::restore(s, tx); })))
        .child(body)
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
        let mut rt = rune::Runtime::new(s, |s, _| sidebar(s), (430.0, 878.0), rune::Env::new(!light, 1.0)); rt.frame(0.0); rt
    }
    fn click_sidebar(rt: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}")); rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(1.0 / 60.0);
    }
    #[test] fn sidebar_uses_electron_geometry_and_single_row_filters() {
        let rt = sidebar_runtime(false); let rect = |key: &str| rt.presented(key).unwrap().0;
        assert_eq!(rect("proposal-search"), [17.0, 118.0, 396.0, 40.0]);
        assert_eq!(rect("proposal-sidebar-refresh"), [383.0, 72.0, 30.0, 30.0]);
        assert_eq!(rect("proposal-caption")[1], 224.0);
        for (key, _) in STATUSES {
            let bounds = rect(&format!("proposal-filter-{key}")); assert_eq!(bounds[1], 166.0); assert_eq!(bounds[3], 40.0);
            assert!(bounds[0] >= 17.0 && bounds[0] + bounds[2] <= 413.0, "{key}: {bounds:?}");
        }
        let group = rect("proposal-group-100000000000000010"); assert!((group[1] - 251.05).abs() < 0.01); assert_eq!(group[3], 52.0);
        assert_eq!(rect("proposal-00000002-2222-4222-8222-222222222222")[3], 46.0);
    }
    #[test] fn proposal_badges_have_source_colours_and_nine_pixel_type_in_both_modes() {
        for light in [false, true] {
            let mut rt = sidebar_runtime(light); click_sidebar(&mut rt, "proposal-filter-all");
            let elements = rt.elements();
            for p in &rt.state.proposals.data.as_ref().unwrap().proposals {
                let badge = elements.iter().find(|e| e.key.as_deref() == Some(&format!("proposal-status-{}", p.id))).unwrap();
                assert_eq!(badge.fill, badge_colors(&rt.state, &p.status).1);
                let label = STATUSES.iter().find(|(key, _)| *key == p.status).unwrap().1;
                let text = elements.iter().find(|e| e.text.as_deref() == Some(label) && e.text_style.as_ref().is_some_and(|style| style.size == 9.0)).unwrap();
                assert_eq!(text.text_color, Some(badge_colors(&rt.state, &p.status).0)); assert_eq!(text.text_style.as_ref().unwrap().line_height, 12.6);
            }
            let group = elements.iter().find(|e| e.key.as_deref() == Some("proposal-project-100000000000000010")).unwrap();
            assert_eq!(group.border_color.is_some(), light);
            if light {
                let cards = light_cards(&rt.state);
                assert_eq!(group.border_color, Some(cards.edge));
                let selected = elements.iter().find(|e| e.key.as_deref() == Some("proposal-00000002-2222-4222-8222-222222222222")).unwrap();
                assert_eq!(selected.fill, cards.selection); assert_eq!(selected.border_color, Some(cards.neutral_edge));
            }
        }
    }
    #[test] fn summary_counts_are_inventory_scoped_not_changed_by_filters() {
        let mut rt = sidebar_runtime(false);
        for (key, value) in [("overview-inbox-count", "2"), ("overview-in progress-count", "1"), ("overview-projects-count", "2")] {
            assert_eq!(rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().text.as_deref(), Some(value));
        }
        click_sidebar(&mut rt, "proposal-filter-progress");
        assert_eq!(rt.state.proposals.filter, "progress");
        assert_eq!(rt.state.proposals.selected.as_deref(), Some("00000003-2222-4222-8222-222222222222"));
        assert_eq!(rt.state.proposals.data.as_ref().unwrap().proposals.len(), 6);
        assert_eq!(rt.elements().iter().find(|e| e.key.as_deref() == Some("overview-inbox-count")).unwrap().text.as_deref(), Some("2"));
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
