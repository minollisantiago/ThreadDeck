//! Selected proposal document. Actions route through the existing reviewed flows;
//! displaying evidence, including HTTP references, never fetches or launches it.
use crate::{State, appearance, proposal_actions, proposals::{self, Evidence, Proposal}, shell};
use rune::{El, ScrollSpec, TextStyle, Tx, col, el, row, text, text_input};

fn font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.55) }
fn copy(s: &State, value: impl Into<String>, size: f32) -> El { text(value.into()).selectable(true).font(font(size)).color(s.preferences.theme().text).w_full().wrap() }
fn heading(s: &State, label: &str) -> El { text(label).font(TextStyle::new(12.0, 500.0).lh(18.6)).color(s.preferences.theme().text).w_full().wrap() }
pub(crate) fn date(ms: u64, time: bool) -> String {
    i64::try_from(ms).ok().and_then(chrono::DateTime::from_timestamp_millis)
        .map(|d| d.with_timezone(&chrono::Local).format(if time { "%-m/%-d/%Y, %-I:%M:%S %p" } else { "%-m/%-d/%Y" }).to_string())
        .unwrap_or_else(|| format!("Time unavailable ({ms})"))
}
fn approach(key: &str) -> &str { crate::proposal_launch::APPROACHES.iter().find(|(value, _, _)| *value == key).map_or(key, |(_, label, _)| *label) }
pub(crate) fn action(s: &State, key: &str, label: &str, icon: Option<&str>, style: &str, callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme(); let primary = style == "primary"; let ink = if primary { t.ground } else if style == "ghost" { t.muted } else { t.text };
    let mut button = row().key(key).role("button").label(label).focusable(true).h(36.0).px(12.0).gap(8.0).center().radius(8.0)
        .fill(if primary { t.accent } else { t.surface }).border(if style == "outline" { 1.0 } else { 0.0 }, t.rule)
        .hover_fill(if primary { appearance::mix(t.accent, t.text, 0.85) } else { t.row }).focus_ring(2.0, 2.0, t.ink);
    if icon == Some("SearchCheck") {
        button = button.child(rune::icon(&rune::Icon { name: "SearchCheck", view: 24.0, body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.35-4.35M8 11l2 2 4-4"/></g>"# }, 14.0).color(ink).a11y_hidden());
    } else if let Some(name) = icon { button = button.child(shell::icon(s, name, 16.0, ink)); }
    button.child(text(label).font(font(11.0)).color(ink)).on_press(callback)
}
fn notice(s: &State, key: &str, message: impl Into<String>) -> El {
    let t = s.preferences.theme();
    copy(s, message, 11.0).key(key).role("alert").font(TextStyle::new(11.0, 400.0).lh(20.9)).color(t.warning).padding(15.0).my(16.0).radius(8.0).border(1.0, t.rule)
}
fn badge(s: &State, p: &Proposal) -> El {
    let (ink, fill) = proposals::badge_colors(s, &p.status);
    let label = proposals::STATUSES.iter().find(|(key, _)| *key == p.status).map_or(p.status.as_str(), |(_, label)| *label);
    row().key("proposal-document-status").role("status").label(label).gap(4.0).px(7.0).py(4.0).center_y().radius(9.0).fill(fill)
        .child(el().size(4.0, 4.0).radius(2.0).fill(ink).a11y_hidden())
        .child(text(label).font(TextStyle::new(9.0, 500.0).lh(12.6)).color(ink))
}
fn evidence(s: &State, index: usize, e: &Evidence) -> El {
    let t = s.preferences.theme();
    let reference = if let Some(url) = crate::rich_text::safe_link(&e.reference).filter(|_| !e.reference.chars().any(char::is_control)) {
        let target = url.to_string();
        row().key(format!("proposal-evidence-link-{index}")).role("link").label(format!("Open {} in browser: {}", e.label, e.reference))
            .focusable(true).focus_ring(2.0, 2.0, t.ink).w_full().gap(6.0).center_y()
            .child(text(&e.reference).selectable(true).font(font(10.0)).color(t.ink).min_w(0.0).wrap())
            .child(shell::icon(s, "ArrowUpRight", 12.0, t.subtle))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.proposals.link_error = None;
                if let Err(error) = tx.open_url_then(&target, |s: &mut State, result, _| {
                    if let Err(error) = result { s.proposals.link_error = Some(format!("Could not open evidence link: {error}")); }
                }) { s.proposals.link_error = Some(format!("Could not open evidence link: {error}")); }
            })
    } else { copy(s, &e.reference, 10.0).color(t.muted) };
    row().key(format!("proposal-evidence-{index}")).w_full().px(16.0).py(12.0).gap(11.0)
        .border_sides([if index > 0 { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0], t.rule)
        .child(shell::icon(s, "FileCode2", 15.0, t.subtle))
        .child(col().grow(1.0).min_w(0.0).gap(6.0).child(copy(s, &e.label, 10.0)).child(reference))
}
fn fact(s: &State, label: &str, value: String, weight: f32) -> El {
    let t = s.preferences.theme();
    col().w(0.0).grow(weight).min_w(0.0).gap(9.0)
        .child(text(label).font(font(8.0).tracking(1.2)).color(t.subtle).w_full().wrap())
        .child(copy(s, value, 10.0).font(TextStyle::new(10.0, 400.0).lh(23.25)))
}
fn selected(s: &State, p: &Proposal) -> El {
    let t = s.preferences.theme(); let w = &s.proposals;
    let project = s.projects.iter().find(|project| project.id == p.project_id);
    let disabled = !proposal_actions::writable(s) || w.actions.locked() || p.pending() || project.is_none();
    let can_open = !w.linking && s.chat_header.connected() && project.is_some();
    let mut body = col().w_full()
        .child(row().key("proposal-kicker").w_full().gap(9.0).center_y()
            .child(shell::icon(s, "Lightbulb", 14.0, t.ink)).child(text("PROPOSAL").font(font(9.0).tracking(1.5)).color(t.ink))
            .child(text(format!("Reviewed {}", date(p.reviewed_at, false))).font(font(9.0)).color(t.subtle).grow(1.0).min_w(0.0).wrap()).child(badge(s, p)))
        .child(el().h(17.0)).child(copy(s, &p.title, 27.0).key("proposal-title").font(TextStyle::new(27.0, 500.0).lh(40.5).tracking(-0.9)))
        .child(el().h(10.0)).child(copy(s, &p.summary, 12.0).key("proposal-summary").font(TextStyle::new(12.0, 400.0).lh(22.8)).color(t.muted)).child(el().h(25.0));
    if project.is_none() { body = body.child(notice(s, "proposal-unregistered", "This project is not in the connected inventory. Session launch is disabled.")); }
    let effort = match p.effort.as_str() { "explore" => "Explore first", "medium" => "Medium", "large" => "Large", _ => "Small" };
    body = body.child(row().key("proposal-facts").w_full().py(22.0).gap(15.0).border_sides([1.0, 0.0, 1.0, 0.0], t.rule)
        .child(fact(s, "KIND", if p.kind == "observed" { "Observed opportunity" } else { "New idea" }.into(), 1.3))
        .child(fact(s, "EFFORT", effort.into(), 0.8))
        .child(fact(s, "PROJECT / CHANNEL", format!("# {}", project.map_or(p.project_id.as_str(), |p| p.name.as_str())), 1.0)))
        .child(el().h(28.0));
    let state = match p.status.as_str() {
        "snoozed" => Some(("proposal-snooze", "Clock3", format!("Snoozed until {}. It returns to the inbox automatically.", p.snoozed_until.map_or("Time unavailable".into(), |at| date(at, true))))),
        "done" => Some(("proposal-done", "Check", "Marked done by you, not inferred from agent activity.".into())),
        "dismissed" => Some(("proposal-dismissed", "X", format!("Dismissed. Discovery will retain this decision.{}", if p.decision_reason.is_empty() { String::new() } else { format!("\n{}", p.decision_reason) }))),
        _ => None,
    };
    if let Some((key, icon, message)) = state {
        body = body.child(row().key(key).w_full().px(17.0).py(15.0).gap(9.0).center_y().radius(8.0).border(1.0, t.rule)
            .child(shell::icon(s, icon, 15.0, t.warning)).child(copy(s, message, 10.0).font(TextStyle::new(10.0, 400.0).lh(18.0)).color(t.muted).grow(1.0).min_w(0.0))).child(el().h(25.0));
    }
    body = body.child(heading(s, "Why consider this?")).child(el().h(12.0))
        .child(copy(s, &p.rationale, 12.0).key("proposal-rationale").font(TextStyle::new(12.0, 400.0).lh(23.4)).color(t.muted))
        .child(el().h(25.0)).child(heading(s, "Evidence and starting points")).child(el().h(12.0));
    let mut evidence_box = col().key("proposal-evidence").w_full().padding(1.0).radius(8.0).fill(t.surface).border(1.0, t.rule);
    for (i, item) in p.evidence.iter().enumerate() { evidence_box = evidence_box.child(evidence(s, i, item)); }
    body = body.child(evidence_box).child(el().h(14.0))
        .child(row().key("proposal-evidence-note").w_full().gap(9.0)
            .child(shell::icon(s, "ShieldCheck", 15.0, t.working).mt(2.0))
            .child(copy(s, if p.kind == "idea" { "A product exploration, not a validated requirement." } else { "Verify the cited evidence before changing code; an opportunity is not necessarily a confirmed defect." }, 10.0)
                .font(TextStyle::new(10.0, 400.0).lh(18.0)).color(t.subtle).grow(1.0).min_w(0.0)))
        .child(el().h(27.0));
    if let Some(session) = &p.session {
        body = body.child(col().key("proposal-session").label(format!("Linked session {} · thread {}", session.id, session.thread_id)).w_full().px(20.0).py(17.0).mb(25.0).radius(8.0).fill(t.surface).border(1.0, t.rule)
            .child(row().w_full().gap(9.0).center_y().child(shell::icon(s, "MessageSquare", 16.0, t.working))
                .child(text(if p.status == "done" { "OUTCOME SESSION" } else { "LINKED SESSION" }).font(font(8.0).tracking(1.0)).color(t.working)))
            .child(row().key("proposal-linked-session-title").role("button").label(format!("Open verified linked session: {}", p.title)).focusable(true).w_full().my(13.0).gap(12.0).center_y().focus_ring(2.0, 2.0, t.ink)
                .child(copy(s, &p.title, 12.0).grow(1.0).min_w(0.0)).child(shell::icon(s, "ArrowUpRight", 15.0, t.text))
                .on_press(|s: &mut State| proposals::open_session(s)).disabled(!can_open))
            .child(copy(s, "Continue this conversation instead of starting duplicate work.", 9.0).font(TextStyle::new(9.0, 400.0).lh(16.2)).color(t.subtle)));
    }
    let submitted = p.session.is_some() && p.launch.is_some();
    body = body.child(row().w_full().gap(12.0).center_y()
        .child(heading(s, if submitted { "Submitted prompt" } else { "Starting prompt" }).grow(1.0).min_w(0.0))
        .child(text(if submitted { approach(&p.launch.as_ref().unwrap().approach) } else { "Editable before launch" }).font(font(8.0)).color(t.subtle)))
        .child(el().h(12.0)).child(copy(s, p.launch.as_ref().filter(|l| l.resolved_at.is_none()).map_or(p.prompt.as_str(), |l| l.prompt.as_str()), 11.0)
            .key("proposal-instruction").font(TextStyle::new(11.0, 400.0).lh(22.0)).color(t.muted).px(22.0).py(20.0).radius(8.0).fill(t.surface).border(1.0, t.rule));
    if let Some(launch) = &p.launch {
        if p.pending() {
            let mut delivery = col().key("proposal-delivery").role("status").w_full().padding(15.0).my(16.0).gap(9.0).radius(8.0).border(1.0, t.rule)
                .child(copy(s, format!("Session delivery: {}", launch.receipt.state), 11.0).color(t.warning))
                .child(copy(s, launch.receipt.error.as_deref().unwrap_or("Waiting for a confirmed session link. Do not start another session."), 11.0).color(t.warning))
                .child(copy(s, format!("Operation {}", launch.id), 9.0).color(t.subtle));
            let mut controls = row().w_full().flex_wrap().gap(10.0).mt(5.0)
                .child(action(s, "proposal-check-delivery", "Check delivery status", None, "outline", |s, _| crate::proposal_delivery::check(s))
                    .disabled(w.delivery.busy || w.actions.busy || !s.chat_header.connected())
                    .opacity(if w.delivery.busy || w.actions.busy || !s.chat_header.connected() { 0.5 } else { 1.0 }));
            if crate::proposal_resolution::eligible(p) {
                controls = controls.child(action(s, "proposal-resolve", "Resolve delivery guard…", None, "outline", |s, _| crate::proposal_resolution::begin(s))
                    .disabled(!proposal_actions::writable(s) || w.actions.busy || project.is_none())
                    .opacity(if !proposal_actions::writable(s) || w.actions.busy || project.is_none() { 0.5 } else { 1.0 }));
            }
            delivery = delivery.child(controls); body = body.child(delivery);
        } else if launch.receipt.state == "submitted" {
            body = body.child(copy(s, format!("Session created using “{}”. Your submitted prompt is retained with the launch record.", approach(&launch.approach)), 9.0)
                .key("proposal-submitted-note").font(TextStyle::new(9.0, 400.0).lh(17.1)).color(t.subtle).mt(13.0));
        } else if let Some(error) = &launch.receipt.error { body = body.child(notice(s, "proposal-receipt-error", error)); }
    }
    let mut actions = col().key("proposal-actions").role("group").label("Proposal actions").w_full().mt(28.0).pt(23.0).border_sides([1.0, 0.0, 0.0, 0.0], t.rule);
    if p.status == "inbox" && p.session.is_none() {
        actions = actions.child(col().w_full().gap(8.0)
            .child(text("Decision note").font(font(10.0)).color(t.muted)).child(text("optional").font(font(9.0)).color(t.subtle))
            .child(text_input(&w.note, font(10.0)).key("proposal-decision-note").label("Decision note (optional)").placeholder("Context for snoozing or dismissing…", t.subtle)
                .single_line().w_full().h(37.5).padding(11.0).color(t.text).fill(t.surface).radius(7.0).border(1.0, t.rule).focus_ring(2.0, 2.0, t.ink)
                // This is a local draft, not a mutation. Background inventory or
                // journal reads must not disable it and steal typing focus.
                .on_edit(|s: &mut State| &mut s.proposals.note)));
    }
    let mut controls = row().w_full().flex_wrap().gap(12.0).mt(20.0);
    if p.session.is_some() {
        controls = controls.child(action(s, "proposal-open-session", "Open session", Some("MessageSquare"), "primary", |s, _| proposals::open_session(s)).disabled(!can_open || w.actions.busy).opacity(if !can_open || w.actions.busy { 0.5 } else { 1.0 }));
    }
    if p.status == "inbox" && p.session.is_none() {
        controls = controls.child(action(s, "proposal-start-session", "Start session", Some("Play"), "primary", crate::proposal_launch::begin).disabled(disabled).opacity(if disabled { 0.5 } else { 1.0 }))
            .child(action(s, "proposal-decide-snoozed", "Snooze for 24 hours", Some("Clock3"), "outline", |s, tx| proposal_actions::begin_with_note(s, "snoozed", tx)).disabled(disabled).opacity(if disabled { 0.5 } else { 1.0 }))
            .child(action(s, "proposal-decide-dismissed", "Dismiss", None, "ghost", |s, tx| proposal_actions::begin_with_note(s, "dismissed", tx)).disabled(disabled).opacity(if disabled { 0.5 } else { 1.0 }));
    } else if p.status == "progress" {
        controls = controls.child(action(s, "proposal-decide-done", "Mark done", Some("Check"), "outline", |s, tx| proposal_actions::begin(s, "done", tx)).disabled(disabled).opacity(if disabled { 0.5 } else { 1.0 }));
    } else {
        controls = controls.child(action(s, "proposal-decide-inbox", "Return to inbox", Some("ArrowLeft"), "outline", |s, tx| proposal_actions::begin(s, "inbox", tx)).disabled(disabled).opacity(if disabled { 0.5 } else { 1.0 }));
    }
    actions = actions.child(controls).child(copy(s, if p.status == "inbox" { "Review the initial prompt before launching. Existing conversation drafts are not changed." } else if !p.decision_reason.is_empty() { &p.decision_reason } else { "Your decision is remembered across discovery runs." }, 9.0)
        .key("proposal-decision").font(TextStyle::new(9.0, 400.0).lh(17.1)).color(t.subtle).mt(13.0));
    body = body.child(actions);
    if w.filter != "all" && w.filter != p.status {
        let status = p.status.clone(); let filter = proposals::STATUSES.iter().find(|(key, _)| *key == p.status).map_or("inbox", |(key, _)| *key);
        body = body.child(row().key("proposal-view-status").role("button").label(format!("View {status} proposals")).focusable(true).min_h(30.0).mt(17.0).gap(7.0).center_y().focus_ring(2.0, 2.0, t.ink)
            .child(text(format!("View {} proposals", if status == "progress" { "in progress" } else { &status })).font(font(10.0)).color(t.ink)).child(shell::icon(s, "ArrowUpRight", 12.0, t.ink))
            .on_press(move |s: &mut State, tx: &mut Tx| proposals::select_filter(s, filter, tx)));
    }
    let mut details = col().w_full().mt(18.0).child(row().key("proposal-details-toggle").role("button").label("Technical details").expanded(w.details).controls("proposal-details-body").focusable(true).min_h(30.0).gap(7.0).center_y().focus_ring(2.0, 2.0, t.ink)
        .child(shell::icon(s, if w.details { "ChevronDown" } else { "ChevronRight" }, 12.0, t.subtle)).child(text("Technical details").font(font(10.0)).color(t.subtle))
        .on_press(|s: &mut State| s.proposals.details = !s.proposals.details));
    if w.details {
        let mut metadata = format!("Created {} · Updated {}\nProposal {} · revision {}", date(p.created_at, true), date(p.updated_at, true), p.id, p.revision);
        if let Some(l) = &p.launch { metadata.push_str(&format!("\nLaunch {} · {} · {}\nCreated {} · Resolved: {}\nReceipt updated {} · {} published messages", l.id, l.approach, l.receipt.state, date(l.created_at, true), l.resolved_at.map_or("Not resolved".into(), |at| date(at, true)), date(l.receipt.updated_at, true), l.receipt.message_ids.len())); }
        if let Some(session) = &p.session { metadata.push_str(&format!("\nLinked session {} · thread {}", session.id, session.thread_id)); }
        details = details.child(copy(s, metadata, 10.0).key("proposal-details-body").color(t.subtle));
    }
    body.child(details)
}
pub fn view(s: &State) -> El {
    let t = s.preferences.theme(); let w = &s.proposals;
    let p = w.data.as_ref().and_then(|d| d.proposals.iter().find(|p| Some(&p.id) == w.selected.as_ref()));
    let project = p.and_then(|p| s.projects.iter().find(|project| project.id == p.project_id)).map_or("Proposals", |p| p.name.as_str());
    let mut body = col().key("proposal-page").w_full().max_w(780.0);
    if w.resolution.visible() { body = body.child(crate::proposal_resolution::view(s).mb(24.0)); }
    if w.actions.record.is_some() || w.actions.error.is_some() { body = body.child(proposal_actions::status(s).mb(24.0)); }
    if let Some(error) = &w.link_error { body = body.child(notice(s, "proposal-link-error", error)); }
    if let Some(error) = &w.delivery.error { body = body.child(notice(s, "proposal-delivery-error", error)); }
    if !s.chat_header.connected() { body = body.child(notice(s, "proposal-disconnected", "Connect the local bridge to load proposals. Displayed evidence may be stale.")); }
    if let Some(error) = &w.error { body = body.child(notice(s, "proposals-error", format!("Proposals unavailable: {error}. Displayed inventory may be stale; refresh before deciding."))); }
    let (px, py) = if let Some(p) = p {
        body = body.child(selected(s, p));
        (48.0, 32.0)
    } else {
        body = body.grow(1.0).justify_center().items_center().child(proposals::empty::view(s));
        if crate::responsive::small(s) { (20.0, 24.0) } else { (24.0, 32.0) }
    };
    col().key("proposals-workspace").grow(1.0).min_w(0.0).h_full().padding(1.0).fill(t.surface).radius(14.0).clip_rounded(14.0).border(1.0, t.rule)
        .child(row().key("proposal-header").w_full().h(90.0).px(24.0).py(18.0).gap(16.0).center_y().border_sides([0.0, 0.0, 1.0, 0.0], t.rule)
            .child(col().grow(1.0).min_w(0.0).gap(6.0)
                .child(row().w_full().gap(7.0).center_y().child(el().size(24.0, 24.0).radius(7.0).fill(appearance::mix(t.accent, t.surface, 0.09)).center().child(text("#").font(font(14.0)).color(t.ink)).a11y_hidden())
                    .child(text(project).font(font(11.0)).color(t.subtle).grow(1.0).min_w(0.0).truncate()))
                .child(text(p.map_or("Proposals", |p| p.title.as_str())).key("proposal-header-title").font(TextStyle::new(14.0, 500.0).lh(21.7)).color(t.text).w_full().truncate()))
            .child(shell::sidebar_tool(s, "proposals-refresh", "Refresh proposals", "RefreshCw", false, |s, _| proposals::refresh(s)).size(36.0, 36.0).disabled(w.busy || !s.chat_header.connected()))
            .child(shell::sidebar_tool(s, "proposals-close", "Return to conversation", "X", false, |s, tx| { s.proposals.visible = false; crate::reading::restore(s, tx); }).size(36.0, 36.0)))
        .child(col().key("proposals-document").w_full().grow(1.0).min_h(0.0).px(px).py(py).items_center().scroll(ScrollSpec::default()).child(body))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(light: bool) -> State {
        let mut s = crate::initial(); s.demo = true; s.replay_mode = false;
        s.preferences = appearance::Preferences { mode: if light { appearance::Mode::Light } else { appearance::Mode::Dark }, dark: appearance::Dark::Charcoal, ..Default::default() };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        let snapshot: crate::client::Snapshot = serde_json::from_value(serde_json::json!({"health":"connected","lastSuccessAt":now,"projects":[]})).unwrap();
        s.chat_header.accept_snapshot(&snapshot, 0.0);
        s.projects = vec![crate::client::Project { id: "100000000000000100".into(), name: "Fixture".into(), sessions: vec![] }];
        proposals::accept(&mut s, proposals::decode(proposals::tests::fixture()).unwrap()); s
    }
    #[test]
    fn document_matches_reference_header_width_type_and_facts() {
        for light in [false, true] {
            let mut rt = rune::Runtime::new(state(light), |s, _| view(s), (896.0, 878.0), rune::Env::new(!light, 1.0)); rt.frame(0.0);
            assert_eq!(rt.presented("proposal-header").unwrap().0[3], 90.0);
            assert_eq!(rt.presented("proposal-page").unwrap().0[2], 780.0);
            assert_eq!(rt.presented("proposal-kicker").unwrap().0[1], 123.0);
            assert_eq!(rt.presented("proposal-title").unwrap().0[3], 40.5);
            assert!((rt.presented("proposal-facts").unwrap().0[3] - 88.65).abs() < 0.05);
            let elements = rt.elements();
            let title = elements.iter().find(|e| e.key.as_deref() == Some("proposal-title")).unwrap();
            assert_eq!(title.text_style.as_ref().unwrap().size, 27.0);
            assert!(elements.iter().find(|e| e.key.as_deref() == Some("proposal-decision-note")).unwrap().focusable,
                "local note must stay editable while writes are locked or background journals are read");
            assert!(!elements.iter().any(|e| e.key.as_deref() == Some("proposals-sidebar")));
            assert!(rt.state.composer.outgoing.is_empty()); assert!(rt.state.proposals.actions.record.is_none());
        }
    }
    #[test]
    fn full_pending_prompt_and_guard_are_visible_without_submitting() {
        let mut s = state(false); let mut fixture = proposals::tests::fixture(); let p = &mut fixture["proposals"][0];
        p["launch"] = serde_json::json!({"id":"11111111-1111-4111-8111-111111111111","proposalId":p["id"],"prompt":"Exact reviewed café prompt","approach":"plan","receipt":{"id":"11111111-1111-4111-8111-111111111111","state":"unknown","messageIds":[],"updatedAt":3},"createdAt":2,"resolvedAt":null});
        proposals::accept(&mut s, proposals::decode(fixture).unwrap());
        let mut rt = rune::Runtime::new(s, |s, _| view(s), (896.0, 1600.0), rune::Env::new(true, 1.0)); rt.frame(0.0);
        assert_eq!(rt.elements().iter().find(|e| e.key.as_deref() == Some("proposal-instruction")).unwrap().text.as_deref(), Some("Exact reviewed café prompt"));
        assert!(rt.find("proposal-check-delivery").is_some()); assert!(rt.find("proposal-resolve").is_some());
        let elements = rt.elements();
        let start = elements.iter().find(|e| e.key.as_deref() == Some("proposal-start-session")).unwrap();
        assert!(!start.focusable); assert_eq!(start.opacity, 0.5);
        assert!(rt.state.proposals.actions.launch_editor.is_none()); assert!(!rt.state.proposals.delivery.busy);
    }
    #[test]
    fn refresh_retains_inline_note_but_removed_selection_clears_it() {
        let mut s = state(false); s.proposals.note = rune::TextEdit::new("Unsaved café note");
        proposals::accept(&mut s, proposals::decode(proposals::tests::fixture()).unwrap());
        assert_eq!(s.proposals.note.text, "Unsaved café note");
        let mut next = proposals::tests::fixture(); next["proposals"][0]["id"] = "33333333-3333-4333-8333-333333333333".into();
        proposals::accept(&mut s, proposals::decode(next).unwrap()); assert!(s.proposals.note.text.is_empty());
    }
}
