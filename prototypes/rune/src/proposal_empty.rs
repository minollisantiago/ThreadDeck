//! Empty proposal document. Discovery is a read-only handoff to Schedules.
use crate::{
    State, dialogs,
    proposal_ui::{action, date},
    responsive, schedules, shell,
};
use rune::{Align, El, TextStyle, Tx, col, el, row, text};

#[path = "proposal_character.rs"]
mod character;

#[derive(Default)]
pub struct Inbox {
    pub details: bool,
    opening: bool,
    error: Option<String>,
    character: character::Character,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Page {
    Unavailable,
    Loading,
    Filtered,
    NoProjects,
    First,
    Reviewed,
}

impl Page {
    fn current(s: &State) -> Self {
        let w = &s.proposals;
        if w.error.is_some() || !s.chat_header.connected() {
            return Self::Unavailable;
        }
        let Some(data) = &w.data else {
            return Self::Loading;
        };
        if !w.query.text.is_empty() || !matches!(w.filter, "inbox" | "all") {
            Self::Filtered
        } else if s.projects.is_empty() {
            Self::NoProjects
        } else if data.reviewed_at.is_none() {
            Self::First
        } else {
            Self::Reviewed
        }
    }
    fn copy(self) -> (&'static str, &'static str) {
        match self {
            Self::Unavailable => ("Proposals unavailable", "Refresh proposals to check the connection."),
            Self::Loading => ("Loading proposals…", "Reading the proposal inbox."),
            Self::Filtered => ("No matching proposals", "Try a different search or clear the filters."),
            Self::NoProjects => ("No projects available", "Register a project or reconnect to view the project inventory."),
            Self::First => ("No proposals yet", "Scan your projects to check for improvements and issues."),
            Self::Reviewed => ("No new proposals", "The last review did not leave any proposals in this inbox."),
        }
    }
    fn artwork(self) -> bool {
        !matches!(self, Self::Unavailable | Self::Loading)
    }
    fn scan(self) -> bool {
        matches!(self, Self::First | Self::Reviewed)
    }
}

fn discovery(s: &State) -> Option<&schedules::Schedule> {
    s.schedules.data.as_ref()?.schedules.iter().find(|task| {
        task.prompt.as_deref().filter(|p| !p.is_empty()).unwrap_or(&task.preview).contains("routines/daily-proposal-discovery.md")
    })
}

fn review(s: &State) -> String {
    if s.schedules.error.is_none()
        && let Some(task) = discovery(s).filter(|t| t.status == "planned")
        && let Ok(at) = chrono::DateTime::parse_from_rfc3339(&task.next_run_at)
    {
        return format!("Next scan: {}", at.with_timezone(&chrono::Local).format("%-m/%-d/%Y, %-I:%M:%S %p"));
    }
    match s.proposals.data.as_ref().and_then(|data| data.reviewed_at) {
        Some(at) => format!("Last review: {}", date(at, true)),
        None => "No discovery scan recorded yet".into(),
    }
}

fn locked(s: &State) -> bool {
    s.schedules.ops.locked() || s.schedules.editor.is_some() || s.schedules.confirmation.is_some()
}

fn open_scan(s: &mut State, _: &mut Tx) {
    if locked(s) || s.proposals.empty.opening || !Page::current(s).scan() {
        return;
    }
    s.proposals.empty.error = None;
    schedules::refresh(s);
    if s.schedules.busy {
        s.proposals.empty.opening = true;
    } else {
        s.proposals.empty.error = Some("Discovery schedules are unavailable. Refresh schedules before running a scan.".into());
    }
}

// Called after both inventory workers. Never navigate from stale data, a late
// response after leaving the inbox, or while another review owns the UI.
pub(super) fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let empty = s.proposals.visible && s.proposals.selected.is_none();
    let page = Page::current(s);
    let covered = s.finder.active
        || s.moonlight.is_some()
        || responsive::is_open(s)
        || s.shell.popup.is_some()
        || crate::workspace_rail::modal_open(s);
    let inbox = &mut s.proposals.empty;
    if empty && page.artwork() {
        inbox.character.tick(now, s.transcript_reduced_motion.get(), covered || inbox.details, tx);
    }
    if !empty || !page.scan() {
        inbox.error = None;
        inbox.opening = false;
        return std::mem::take(&mut inbox.details);
    }
    if !inbox.opening {
        return false;
    }
    if covered || inbox.details || locked(s) {
        s.proposals.empty.opening = false;
        return true;
    }
    if s.schedules.busy {
        return false;
    }
    s.proposals.empty.opening = false;
    if let Some(error) = &s.schedules.error {
        s.proposals.empty.error = Some(error.clone());
    } else if !s.controls.supports("schedules-v1") || s.schedules.data.is_none() {
        s.proposals.empty.error = Some("Discovery schedules are unavailable. Refresh schedules before running a scan.".into());
    } else if let Some(id) = discovery(s).map(|task| task.id) {
        schedules::show(s, tx);
        schedules::select(s, id, tx);
        tx.scroll_to_y("schedules-document", 0.0);
    } else {
        s.proposals.empty.error = Some("No proposal discovery routine was found. Configure it in Schedules first.".into());
    }
    true
}

fn link(s: &State, key: &str, label: &str, callback: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    dialogs::press(
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .focus_ring(2.0, 2.0, t.ink)
            .center()
            .gap(5.0)
            .py(6.0)
            .hover_group()
            .child(text(label).font(dialogs::font(10.0)).color(t.subtle).group_color(t.text))
            .child(shell::icon(s, "ArrowUpRight", 12.0, t.subtle)),
        callback,
    )
}

pub(crate) fn view(s: &State) -> El {
    let t = s.preferences.theme();
    let small = responsive::small(s);
    let page = Page::current(s);
    let (title, description) = page.copy();
    let inbox = &s.proposals.empty;
    let mut body = col().key("proposal-document-empty").w_full().max_w(560.0).items_center();
    if page.artwork() {
        body = body.child(character::view(s).mb(16.0));
    }
    let size = if small { 22.0 } else { 23.0 };
    body = body
        .child(
            text(title)
                .key("proposal-empty-heading")
                .role("status")
                .color(t.text)
                .w_full()
                .align(Align::Center)
                .font(TextStyle::new(size, 500.0).lh(size * 1.5).tracking(-0.6))
                .wrap()
                .mb(12.0),
        )
        .child(
            text(description)
                .color(t.muted)
                .font(TextStyle::new(11.0, 400.0).lh(20.9))
                .align(Align::Center)
                .w_full()
                .max_w(400.0)
                .wrap(),
        );
    let mut actions = row().w_full().flex_wrap().center().gap(if small { 14.0 } else { 22.0 }).mt(24.0);
    actions = match page {
        Page::Unavailable => actions.child(
            action(s, "proposal-empty-refresh", "Refresh proposals", Some("RefreshCw"), "outline", |s, _| {
                if !s.chat_header.connected() {
                    s.proposals.next_refresh = 0.;
                    crate::refresh(s);
                    crate::session_controls::refresh(s);
                }
                super::refresh(s);
            })
            .disabled(s.proposals.busy),
        ),
        Page::Filtered => actions.child(action(s, "proposal-clear-filters", "Clear filters", None, "primary", |s, tx| {
            s.proposals.query.clear();
            super::select_filter(s, "inbox", tx);
            tx.focus(
                if responsive::narrow(s) || s.preferences.sidebar_hidden { "proposals-refresh" } else { "proposal-search" },
                true,
            );
        })),
        Page::First | Page::Reviewed => actions
            .child(
                action(
                    s,
                    "proposal-scan",
                    if inbox.opening { "Opening scan routine…" } else { "Scan projects" },
                    Some("SearchCheck"),
                    "primary",
                    open_scan,
                )
                .disabled(inbox.opening || locked(s))
                .help("Open the discovery routine for review in Schedules"),
            )
            .child(link(s, "proposal-scan-details", "Scan details", |s, tx| {
                s.proposals.empty.details = true;
                tx.focus("proposal-scan-close", true);
            })),
        _ => actions,
    };
    if responsive::narrow(s) && page != Page::Loading {
        actions = actions.child(dialogs::press(
            el().key("proposal-browse")
                .role("button")
                .label("Browse projects")
                .focusable(true)
                .focus_ring(2.0, 2.0, t.ink)
                .py(6.0)
                .child(text("Browse projects").font(dialogs::font(10.0)).color(t.subtle)),
            |s, tx| {
                responsive::reveal(s, tx);
                tx.focus("proposal-search", true);
            },
        ));
    }
    body = body.child(actions);
    if page.scan() {
        let size = if small { 8.0 } else { 9.0 };
        body = body
            .child(
                row().max_w(560.0).center().gap(7.0).mt(14.0).child(shell::icon(s, "ShieldCheck", 13.0, t.working)).child(
                    text("Review and confirm the run in Schedules. Scans do not change code.")
                        .font(TextStyle::new(size, 400.0).lh(size * 1.9))
                        .color(t.subtle)
                        .min_w(0.0)
                        .wrap()
                        .align(Align::Center),
                ),
            )
            .child(
                row()
                    .w_full()
                    .max_w(430.0)
                    .mt(27.0)
                    .pt(23.0)
                    .center()
                    .gap(8.0)
                    .border_sides([1.0, 0.0, 0.0, 0.0], t.rule)
                    .child(shell::icon(s, "Clock3", 13.0, t.subtle))
                    .child(
                        text(review(s))
                            .key("proposal-empty-review")
                            .font(TextStyle::new(9.0, 400.0).lh(17.1))
                            .color(t.subtle)
                            .wrap(),
                    ),
            );
        if let Some(error) = &inbox.error {
            body = body
                .child(
                    text(error)
                        .key("proposal-scan-error")
                        .role("alert")
                        .font(dialogs::font(11.0))
                        .mt(16.0)
                        .w_full()
                        .wrap_anywhere()
                        .align(Align::Center)
                        .color(t.danger),
                )
                .child(link(s, "proposal-open-schedules", "Open schedules", schedules::open).mt(8.0));
        }
    }
    body
}

fn close(s: &mut State, tx: &mut Tx) {
    s.proposals.empty.details = false;
    tx.focus("proposal-scan-details", true);
}

pub(crate) fn modal(s: &State, viewport: (f32, f32)) -> El {
    if !s.proposals.visible || !s.proposals.empty.details {
        return el();
    }
    let t = s.preferences.theme();
    let mut content = col()
        .w_full()
        .padding(26.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(15.0)
                .child(text("Scan details").font(TextStyle::new(20.0, 500.0).tracking(-0.5)).color(t.text).grow(1.0))
                .child(dialogs::close_button(s, "proposal-scan-close", "Close scan details", close)),
        )
        .child(el().h(20.0));
    for (i, step) in [
        "Review recent changes, issues and active sessions in registered projects.",
        "Check evidence and compare with existing proposals, snoozes and dismissals.",
        "Add proposals to the inbox. Implementation needs a separate approval.",
    ]
    .iter()
    .enumerate()
    {
        let font = TextStyle::new(11.0, 400.0).lh(20.9);
        content = content.child(
            row()
                .w_full()
                .py(8.0)
                .child(text(format!("{}.", i + 1)).w(20.0).font(font).color(t.muted))
                .child(text(*step).font(font).color(t.muted).grow(1.0).min_w(0.0).wrap()),
        );
    }
    content = content.child(text("Scan projects opens the configured discovery routine. Use its Run now action to review and confirm the dispatch.")
        .font(TextStyle::new(10.0, 400.0).lh(19.0)).color(t.muted).w_full().wrap().my(20.0))
        .child(action(s, "proposal-scan-done", "Close", None, "outline", close).self_start());
    dialogs::overlay("proposal-scan-dialog", "Scan details", "proposal-scan-details", close)
        .backdrop_blur(4.0)
        .fill(crate::appearance::hex("#05050b").alpha(0.67))
        .child(dialogs::frame(s, "proposal-scan-panel", 500.0).child(dialogs::scroll_body(content, viewport.1 * 0.85)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, Runtime};

    fn state() -> State {
        let mut s = crate::initial();
        s.demo = true;
        s.replay_mode = false;
        s.proposals.visible = true;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        s.chat_header.accept_snapshot(
            &serde_json::from_value(serde_json::json!({"health":"connected","lastSuccessAt":now,"projects":[]})).unwrap(),
            0.0,
        );
        s.projects = vec![crate::client::Project { id: "100000000000000100".into(), name: "Fixture".into(), sessions: vec![] }];
        super::super::accept(&mut s, super::super::Inventory { proposals: vec![], reviewed_at: None });
        s
    }

    fn press(rt: &mut Runtime<State>, key: Key) {
        rt.key(key.clone().into());
        rt.key_up(key.into());
        rt.frame(0.016);
    }

    #[test]
    fn details_trap_and_restore_keyboard_focus_without_dispatch() {
        let mut rt = Runtime::new(state(), crate::ui::view, (430., 640.), Env::new(true, 1.));
        rt.set_system_reduced_motion(true);
        for _ in 0..3 {
            rt.frame(0.016);
        }
        assert!(rt.find("proposal-animation").is_none());
        rt.update(|_, tx| tx.focus("proposal-scan-details", true));
        rt.frame(0.016);
        press(&mut rt, Key::Enter);
        assert!(rt.find("proposal-scan-dialog").is_some());
        press(&mut rt, Key::Escape);
        assert!(rt.find("proposal-scan-dialog").is_none());
        press(&mut rt, Key::Enter);
        assert!(rt.find("proposal-scan-dialog").is_some());
        assert!(!rt.state.schedules.busy && rt.state.schedules.confirmation.is_none());
        assert!(rt.state.schedules.ops.record.is_none() && rt.state.composer.outgoing.is_empty());
    }

    #[test]
    fn stale_locked_or_abandoned_discovery_cannot_navigate_or_dispatch() {
        for scenario in ["stale", "locked", "abandoned", "success"] {
            let mut s = state();
            let mut tx = Tx::default();
            s.controls.info = Some(
                serde_json::from_value(
                    serde_json::json!({"actor":"local-operator","protocol":1,"capabilities":["schedules-v1"]}),
                )
                .unwrap(),
            );
            s.schedules.data = Some(serde_json::from_value(serde_json::json!({"checkedAt":1, "schedules":[{
                "id":9, "projectId":"100000000000000100", "status":"planned", "kind":"cron", "expression":"0 12 * * *", "timezone":"UTC",
                "nextRunAt":"2027-01-01T12:00:00Z", "preview":"Read routines/daily-proposal-discovery.md", "notifyOnly":false,
                "allowConcurrency":false, "revision":"a".repeat(64), "editable":true
            }]})).unwrap());
            s.proposals.empty.opening = true;
            s.schedules.busy = true;
            poll(&mut s, 1., &mut tx);
            assert!(!s.schedules.visible && s.proposals.empty.opening);
            match scenario {
                "stale" => s.schedules.error = Some("offline".into()),
                "locked" => s.schedules.ops.error = Some("unresolved".into()),
                "abandoned" => s.proposals.visible = false,
                _ => (),
            }
            s.schedules.busy = false;
            poll(&mut s, 2., &mut tx);
            assert_eq!(s.schedules.visible, scenario == "success");
            assert_eq!(s.schedules.selected, (scenario == "success").then_some(9));
            assert!(!s.proposals.empty.opening && s.schedules.confirmation.is_none() && s.schedules.ops.record.is_none());
        }
    }
}
