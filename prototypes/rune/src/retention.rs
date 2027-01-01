//! Shared retention decisions live on ThreadDeck. Only local protections and
//! ephemeral UI state belong to the native client.
use crate::{
    State,
    client::{self, Session},
    dialogs,
};
use rune::{El, Latest, TextEdit, Tx, col, el, row, text, text_input};
use serde_json::{Value, json};
use std::{cell::OnceCell, collections::HashSet, time::Duration};

type Position = (usize, usize);
pub mod removal;

pub struct Manager {
    pub removal: Option<removal::Review>,
    pub worker: Latest<(String, Result<Value, String>)>,
    busy: bool,
    pub open: bool,
    next: f64,
    view: Value,
    hidden: HashSet<String>,
    protected: HashSet<String>,
    kept: HashSet<String>,
    index: OnceCell<Vec<(Position, String)>>,
    matches: OnceCell<Vec<Position>>,
    query: TextEdit,
    confirm: TextEdit,
    days: TextEdit,
    delete_days: TextEdit,
    project: Option<String>,
    choosing_project: bool,
    only_hidden: bool,
    page: usize,
    pub settings: bool,
    policy_project: Option<String>,
    policy_revision: Value,
    selected: HashSet<String>,
    plans: Vec<Value>,
    copies: Option<Vec<Value>>,
    message: String,
}
impl Manager {
    pub fn new() -> Self {
        Self {
            removal: None,
            worker: Latest::default(),
            busy: false,
            open: false,
            next: 0.,
            view: Value::Null,
            hidden: HashSet::new(),
            protected: HashSet::new(),
            kept: HashSet::new(),
            index: OnceCell::new(),
            matches: OnceCell::new(),
            query: TextEdit::new(""),
            confirm: TextEdit::new(""),
            days: TextEdit::new("30"),
            delete_days: TextEdit::new("60"),
            project: None,
            choosing_project: false,
            only_hidden: false,
            page: 0,
            settings: false,
            policy_project: None,
            policy_revision: Value::Null,
            selected: HashSet::new(),
            plans: vec![],
            copies: None,
            message: String::new(),
        }
    }
    pub fn inventory_changed(&mut self) {
        self.index.take();
        self.matches.take();
    }

    fn update_view(&mut self, value: &Value) {
        let ids = |key: &str| -> HashSet<String> {
            value[key].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect()
        };
        let hidden = ids("hidden");
        if self.only_hidden && self.hidden != hidden { self.matches.take(); }
        self.hidden = hidden;
        self.protected = ids("protected");
        self.kept = ids("kept");
        self.view = value.clone();
    }
}

// Build only when browsing. Store positions so the page reads the current
// sessions directly, without cloning every conversation on each Rune frame.
fn matches(s: &State) -> &[Position] {
    let m = &s.retention;
    m.matches.get_or_init(|| {
        let index = m.index.get_or_init(|| {
            let mut rows = Vec::new();
            for (i, p) in s.projects.iter().enumerate() {
                for (j, x) in p.sessions.iter().enumerate() {
                    rows.push(((i, j), format!("{} {}", p.name, x.title).to_lowercase()));
                }
            }
            rows.sort_by_key(|&((i,j), _)| s.projects[i].sessions[j].updated_at);
            rows
        });
        let query = m.query.text.to_lowercase();
        index.iter().filter_map(|&((i,j), ref label)| {
            let p = &s.projects[i];
            (m.project.as_ref().is_none_or(|id| id == &p.id)
                && (!m.only_hidden || m.hidden.contains(&p.sessions[j].id))
                && label.contains(&query)).then_some((i,j))
        }).collect()
    })
}

fn select_eligible(s: &mut State, _: &mut Tx) {
    s.retention.selected = matches(s).iter().filter_map(|&(i,j)| {
        let id = &s.projects[i].sessions[j].id;
        (!s.retention.protected.contains(id)).then(|| id.clone())
    }).collect();
}

fn review_selection(s: &mut State, _: &mut Tx) {
    let m = &s.retention;
    let jobs: Vec<_> = matches(s).iter().filter_map(|&(i,j)| {
        let p = &s.projects[i];
        let id = &p.sessions[j].id;
        (m.selected.contains(id) && m.hidden.contains(id) && !m.protected.contains(id))
            .then(|| json!({"action":"preview","id":id,"projectId":p.id}))
    }).collect();
    if jobs.len() == m.selected.len() && (jobs.len() == 1 || m.project.is_some()) {
        request(s, jobs);
    } else {
        s.retention.message = "Selection changed. Check the selected conversations and try again.".into();
    }
}

pub fn hidden(s: &State, x: &Session) -> bool {
    s.retention.hidden.contains(&x.id)
        && x.status == "idle"
        && x.agent_count == 0
        && !crate::shell::unread(s, x)
        && x.thread_id.as_ref().is_some_and(|t| {
            s.thread.as_ref() != Some(t) && !s.pins.ids.contains(t) && !crate::later::contains(s, t)
        })
}
fn sync(s: &State) -> Value {
    let mut protected = Vec::new();
    for x in s.projects.iter().flat_map(|p| &p.sessions) {
        let Some(t) = &x.thread_id else { continue };
        if s.pins.ids.contains(t)
            || crate::later::contains(s, t)
            || crate::shell::unread(s, x)
            || s.composer
                .drafts
                .get(t)
                .is_some_and(|d| !d.text.text.is_empty() || !d.files.is_empty())
            || s.composer.outgoing.iter().any(|o| &o.thread == t)
        {
            protected.push(x.id.clone());
        }
    }
    // One durable profile for the main Rune window. Detached windows only
    // lease their open thread; they must not replace the main protection set.
    json!({"action":"sync","profile":"ecf06487-8dcd-4edd-84e0-7c3735c3144f","window":s.desktop_id,"selected":s.thread,"protected":protected,"detached":s.detached})
}
fn request(s: &mut State, jobs: Vec<Value>) {
    dispatch(s, jobs, None);
}
fn dispatch(s: &mut State, jobs: Vec<Value>, direct_thread: Option<String>) {
    if s.demo || s.retention.busy || jobs.is_empty() {
        return;
    }
    s.retention.busy = true;
    s.retention.worker.request((s.port, jobs, direct_thread), |(port, jobs, direct_thread)| {
        let direct = direct_thread.is_some();
        let action = if direct { "thread".to_owned() } else { jobs[0]["action"].as_str().unwrap_or_default().to_owned() };
        let mut results = vec![];
        for mut job in jobs {
            if job["action"] == "sync" {
                match crate::draft_store::Store::protected_drafts() {
                    Ok(drafts) if direct_thread.as_ref().is_some_and(|t| drafts.contains(t)) => {
                        return (action, Err("Clear the saved draft before deleting this thread.".into()));
                    }
                    Ok(drafts) => job["protected"]
                        .as_array_mut()
                        .unwrap()
                        .extend(drafts.into_iter().map(Value::String)),
                    Err(_) => {
                        return (
                            action,
                            Err("Cannot read saved drafts. Retention sync paused.".into()),
                        );
                    }
                }
            }
            match client::post_timeout(port, "/api/retention", &job, Duration::from_secs(180)) {
                Ok(value) => results.push(value),
                Err(e) => {
                    if direct { return (action, Err(e)); }
                    return (
                        action,
                        Err(format!("{} confirmed. Stopped: {e}", results.len())),
                    );
                }
            }
        }
        (action, Ok(Value::Array(results)))
    });
}
fn send(s: &mut State, job: Value) {
    request(s, vec![job])
}
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if s.demo {
        return false;
    }
    let mut changed = false;
    if let Some((action, result)) = s.retention.worker.take() {
        changed = true;
        if action == "thread" {
            s.retention.busy = false;
            removal::finish(s, result, tx);
            tx.request_poll();
            return true;
        }
        let m = &mut s.retention;
        m.busy = false;
        if action == "delete" {
            m.plans.clear();
            m.confirm = TextEdit::new("");
            m.selected.clear();
            m.next = 0.;
        }
        match result {
            Err(e) => m.message = e,
            Ok(list) => {
                let value = &list[0];
                if value["policy"].is_object() {
                    m.update_view(value);
                    if action != "sync" {
                        m.message = "Changes saved".into();
                        m.selected.clear();
                        m.settings = false;
                        m.choosing_project = false;
                        m.confirm = TextEdit::new("");
                    }
                } else {
                    match action.as_str() {
                        "backups" if m.open => m.copies = value.as_array().cloned(),
                        "preview" if m.open => {
                            m.plans = list.as_array().cloned().unwrap_or_default();
                            m.confirm = TextEdit::new("");
                            tx.focus("retention-confirm", true);
                        }
                        "export" => {
                            m.message = format!(
                                "Private export: {}",
                                value["filename"].as_str().unwrap_or_default()
                            )
                        }
                        "recover" => {
                            m.message = if value["linked"] == true {
                                "Imported transcript"
                            } else {
                                "Imported. Relink in Kimaki to resume"
                            }
                            .into();
                            m.copies = None;
                            m.next = 0.;
                        }
                        "delete" => {
                            m.message = "Deleted. See Exports for transcript recovery.".into()
                        }
                        _ => (),
                    }
                }
            }
        }
    }
    if !s.retention.busy && removal::start_preview(s) { return true; }
    if !s.retention.busy
        && now >= s.retention.next
        && s.chat_header.connected()
        && !s.projects.is_empty()
        && s.pins.error.is_none()
        && s.later.borrow().error.is_none()
        && s.manual_unread.borrow().error.is_none()
    {
        s.retention.next = now + 30.;
        send(s, sync(s));
    }
    tx.wake_after(Duration::from_secs(30));
    changed
}
pub fn open(s: &mut State, tx: &mut Tx) {
    if s.demo {
        return;
    }
    if s.retention.open { close(s,tx); return; }
    crate::reading::leave(s,tx);
    crate::catch_up::leave(s,tx);
    s.finder.clear();
    s.responsive.drawer = false;
    s.retention.open = true;
    s.retention.next = 0.;
    tx.focus("retention-query", true);
    tx.request_poll();
}
pub fn close(s: &mut State, tx: &mut Tx) {
    let m = &mut s.retention;
    if !m.open {return;}
    m.open = false;
    m.inventory_changed();
    m.choosing_project = false;
    m.plans.clear();
    m.copies = None;
    m.settings = false;
    m.selected.clear();
    m.confirm = TextEdit::new("");
    crate::reading::restore(s,tx);
}
fn input(s: &State, edit: &TextEdit, key: &str, label: &str) -> El {
    let t = s.preferences.theme();
    text_input(edit, dialogs::font(12.))
        .key(key)
        .label(label)
        .placeholder(label, t.subtle)
        .single_line()
        .h(40.)
        .w_full()
        .px(10.)
        .color(t.text)
        .fill(t.ground)
        .border(1., t.rule)
        .radius(6.)
        .focus_ring(2., 1., t.ink)
}
fn action(s: &State, key: &str, label: &str, cb: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    crate::schedule_ui::action(s, key, label, None, "outline", cb).disabled(s.retention.busy)
}
fn policy(s: &mut State, enabled: bool, delete: bool) {
    let m = &s.retention;
    let project = if delete { m.policy_project.clone() } else { None };
    if delete && (project.is_none() || m.confirm.text != "DELETE") {
        s.retention.message = "Choose a project and type DELETE".into();
        return;
    }
    send(
        s,
        json!({"action":"policy","revision":m.policy_revision,"confirmation":m.confirm.text,"policy":{"enabled":enabled,"days":m.days.text.parse::<u32>().ok(),"deleteDays":m.delete_days.text.parse::<u32>().ok(),"projectId":project}}),
    );
}

fn open_settings(s: &mut State, tx: &mut Tx) {
    let m = &mut s.retention;
    m.settings = true;
    m.choosing_project = false;
    m.message.clear();
    m.confirm = TextEdit::new("");
    let policy = &m.view["policy"];
    m.days = TextEdit::new(policy["days"].to_string());
    m.delete_days = TextEdit::new(policy["deleteDays"].to_string());
    m.policy_project = policy["projectId"].as_str().map(str::to_owned);
    m.policy_revision = m.view["revision"].clone();
    tx.focus("hide-days", true);
}

fn cancel_settings(s: &mut State, _: &mut Tx) {
    let m = &mut s.retention;
    if m.busy { return; }
    m.settings = false;
    m.choosing_project = false;
    m.message.clear();
    m.confirm = TextEdit::new("");
}

fn project_select(s: &State, policy: bool) -> El {
    let t = s.preferences.theme();
    let m = &s.retention;
    let (key, empty, selected) = if policy {
        ("policy-project", "Off", &m.policy_project)
    } else {
        ("retention-project", "All projects", &m.project)
    };
    let label = selected.as_deref().map_or(empty, |id| {
        s.projects.iter().find(|p| p.id == id).map_or(id, |p| p.name.as_str())
    });
    let expanded = m.choosing_project && m.settings == policy;
    let trigger = row().key(key).role("button").label(label).focusable(true).expanded(expanded)
        .w_full().h(if policy { 40. } else { 36. }).px(12.).gap(10.).center_y().radius(7.)
        .fill(if policy { t.ground } else { t.surface }).hover_fill(t.hover)
        .border(1., t.rule).focus_ring(2., 1., t.ink).disabled(m.busy)
        .child(text(label).font(dialogs::font(12.)).color(t.text).grow(1.).min_w(0.).truncate())
        .child(crate::shell::icon(s,"ChevronDown",14.,t.muted));
    dialogs::press(trigger, |s,_| s.retention.choosing_project = !s.retention.choosing_project)
}

fn project_choices(s: &State, policy: bool) -> El {
    let m = &s.retention;
    let mut choices = col().key("retention-projects").w_full().gap(6.).max_h(200.).scroll(rune::ScrollSpec::default());
    for (key, item) in std::iter::once(None).chain(s.projects.iter().map(Some)).enumerate() {
        let id = item.map(|p| p.id.clone());
        let label = item.map_or(if policy {"Off"} else {"All projects"}, |p| p.name.as_str());
        let selected = if policy {id == m.policy_project} else {id == m.project};
        choices = choices.child(crate::schedule_ui::action(s, &format!("retention-choice-{key}"), label, None, if selected {"primary"} else {"outline"}, move |s, tx| {
            let m = &mut s.retention;
            m.choosing_project = false;
            m.confirm = TextEdit::new("");
            if policy {
                m.policy_project = id.clone();
                tx.focus("policy-project", true);
            } else {
                m.project = id.clone();
                m.matches.take();
                m.page = 0;
                m.selected.clear();
                tx.focus("retention-project", true);
            }
        }).disabled(m.busy));
    }
    choices
}

pub fn settings_dialog(s: &State, viewport: (f32, f32)) -> El {
    let m = &s.retention;
    if !m.open || !m.settings { return el(); }
    let t = s.preferences.theme();
    let note = |label: &str| text(label).font(dialogs::font(11.).lh(20.)).color(t.muted).w_full().wrap();
    let mut form = col().w_full().padding(18.).gap(10.)
        .child(row().w_full().center_y()
            .child(text("Retention settings").font(rune::TextStyle::new(15.,500.)).color(t.text).grow(1.))
            .child(dialogs::close_button(s,"cancel-policy","Close retention settings",cancel_settings).disabled(m.busy)))
        .child(note(if m.view["policy"]["enabled"] == true {"Automatic hiding is on."} else {"Automatic hiding is off."}))
        .child(note("Hide after (days)"))
        .child(input(s,&m.days,"hide-days","Hide after (days)").on_edit(|s:&mut State|&mut s.retention.days))
        .child(note("Delete after (days)"))
        .child(input(s,&m.delete_days,"delete-days","Delete after (days)").on_edit(|s:&mut State|&mut s.retention.delete_days))
        .child(note("Automatic deletion"))
        .child(project_select(s,true));
    if m.choosing_project { form = form.child(project_choices(s,true)); }
    form = form.child(note("Both limits count from the latest session or child activity. Restore resets the clock."));
    if let Some(id) = &m.policy_project {
        form = form.child(note(&format!("Project {id}: delete hidden OpenCode sessions and children at least 24 hours after hiding and enabling. Discord stays. Transcript recovery is limited.")))
            .child(input(s,&m.confirm,"retention-confirm","Type DELETE to enable").on_edit(|s:&mut State|&mut s.retention.confirm));
    }
    if !m.message.is_empty() { form = form.child(note(&m.message).role("alert").color(t.danger)); }
    let delete = m.policy_project.is_some();
    let ready = !delete || (m.confirm.text == "DELETE" && s.projects.iter().any(|p| Some(&p.id) == m.policy_project.as_ref()));
    form = form.child(row().gap(10.).flex_wrap()
        .child(action(s,"disable-policy","Disable both",|s,_|policy(s,false,false)))
        .child(action(s,"cancel-policy-button","Cancel",cancel_settings))
        .child(action(s,"save-policy","Save policy",move |s,_|policy(s,true,delete)).disabled(m.busy || !ready)));
    dialogs::overlay("retention-settings-dialog","Retention settings","retention-settings",cancel_settings)
        .child(dialogs::frame(s,"retention-settings-frame",520.).child(dialogs::scroll_body(form,viewport.1-36.)))
}

pub fn view(s: &State) -> El {
    let m = &s.retention;
    if !m.open {
        return el();
    }
    let t = s.preferences.theme();
    let note = |label: String| {
        text(label)
            .font(dialogs::font(11.).lh(20.9))
            .color(t.muted)
            .w_full()
            .wrap()
    };
    let mut body = col().key("retention-page").w_full().max_w(800.).gap(10.)
        .child(row().center_y().gap(9.).child(text("THREADS").font(dialogs::font(9.).tracking(1.5)).color(t.ink))
            .child(text(format!("{} {}",s.projects.len(),if s.projects.len()==1 {"project"}else{"projects"})).font(dialogs::font(9.)).color(t.subtle)))
        .child(text("Manage conversations").font(rune::TextStyle::new(if crate::responsive::small(s){22.}else{26.},500.).tracking(-1.)).color(t.text).w_full().wrap())
        .child(note(format!("{} hidden · {} kept · {} past deletion age",m.hidden.len(),m.view["kept"].as_array().map_or(0,Vec::len),m.view["due"].as_array().map_or(0,Vec::len))).mb(16.));
    if !m.message.is_empty() {
        body = body.child(note(m.message.clone()).role("status"));
    }
    if let Some(message) = m.view["notice"].as_str().filter(|n| !n.is_empty()) {
        body = body.child(note(message.into()));
    }
    let confirm = || {
        input(s, &m.confirm, "retention-confirm", "Type DELETE")
            .on_edit(|s: &mut State| &mut s.retention.confirm)
    };
    if !m.plans.is_empty() {
        body=body.child(note("Delete from OpenCode including children? Discord stays. Transcript exports cannot restore files, full history or links.".into()));
        for p in &m.plans {
            body = body.child(note(format!(
                "{} · {} sessions",
                p["title"].as_str().unwrap_or_default(),
                p["count"]
            )));
        }
        body=body.child(confirm()).child(row().gap(10.).flex_wrap().child(action(s,"cancel-removal","Cancel",|s,_|s.retention.plans.clear())).child(crate::schedule_ui::action(s,"confirm-removal","Delete permanently",None,"danger",|s,_|{
            if s.retention.confirm.text=="DELETE" {request(s,s.retention.plans.iter().map(|p|json!({"action":"delete","confirmation":"DELETE","token":p["token"]})).collect())}
        }).disabled(m.busy||m.confirm.text!="DELETE")));
    } else if let Some(copies) = &m.copies {
        body=body.child(action(s,"retention-back","Back",|s,_|s.retention.copies=None)).child(note("Private transcript exports may contain secrets. Recovery imports projected messages only.".into()));
        for b in copies {
            let id = b["id"].clone();
            body = body.child(note(format!(
                "{} · {} · {}",
                b["title"], b["status"], b["filename"]
            )));
            if matches!(
                b["status"].as_str(),
                Some("Deleted" | "Uncertain" | "Removing" | "Restoring")
            ) {
                body = body.child(action(
                    s,
                    &format!("recover-{id}"),
                    "Recover transcript",
                    move |s, _| send(s, json!({"action":"recover","backup":id})),
                ));
            }
        }
    } else {
        let project = m
            .project
            .as_ref()
            .and_then(|id| s.projects.iter().find(|p| p.id == *id));
        body = body.child(
            row().gap(10.)
                .flex_wrap()
                .child(project_select(s,false).w(180.))
                .child(action(s,"retention-settings","Retention settings",open_settings).disabled(m.busy || !m.view["policy"].is_object()))
                .child(action(s, "retention-exports", "Exports & recovery", |s, _| {
                    send(s, json!({"action":"backups"}))
                })),
        );
        if m.choosing_project && !m.settings { body = body.child(project_choices(s,false)); }
        {
            let matches = matches(s);
            let page = m.page.min(matches.len().saturating_sub(1) / 25);
            body = body
                .child(row().w_full().center_y().mt(22.)
                    .child(text("Conversations").font(rune::TextStyle::new(12.,500.)).color(t.text).grow(1.))
                    .child(text(format!("{} matches · Oldest first",matches.len())).font(dialogs::font(10.)).color(t.subtle)))
                .child(
                    input(s, &m.query, "retention-query", "Search title or project").on_edit(
                        |s: &mut State| {
                            s.retention.matches.take();
                            s.retention.page = 0;
                            s.retention.selected.clear();
                            &mut s.retention.query
                        },
                    ),
                )
                .child(
                    row().gap(10.)
                        .flex_wrap()
                        .child(action(
                            s,
                            "hidden-only",
                            if m.only_hidden {
                                "Show all"
                            } else {
                                "Hidden only"
                            },
                            |s, _| {
                                s.retention.only_hidden = !s.retention.only_hidden;
                                s.retention.matches.take();
                                s.retention.selected.clear();
                                s.retention.page = 0;
                            },
                        ))
                        .child(
                            action(s, "retention-prev", "Previous", move |s, _| {
                                s.retention.page = page.saturating_sub(1)
                            })
                            .disabled(page == 0),
                        )
                        .child(
                            action(s, "retention-next", "Next", move |s, _| {
                                s.retention.page = page + 1
                            })
                            .disabled((page + 1) * 25 >= matches.len()),
                        ),
                );
            if project.is_some() {
                body = body.child(action(
                    s,
                    "retention-select",
                    "Select all eligible matches",
                    select_eligible,
                ));
            }
            if !m.selected.is_empty() {
                let mut actions =
                    row().gap(10.)
                        .flex_wrap()
                        .child(action(s, "clear-selection", "Clear", |s, _| {
                            s.retention.selected.clear()
                        }));
                for (key, label) in [
                    ("hide", "Hide"),
                    ("restore", "Restore"),
                    ("keep", "Keep"),
                    ("release", "Release"),
                ] {
                    actions = actions.child(action(s, key, label, move |s, _| {
                        send(s, json!({"action":key,"ids":s.retention.selected}))
                    }));
                }
                if (m.selected.len() == 1 || project.is_some()) && m.selected.is_subset(&m.hidden) && m.selected.is_disjoint(&m.protected) {
                    actions = actions.child(action(
                        s,
                        "review-removal",
                        "Review deletion…",
                        review_selection,
                    ));
                }
                body=body.child(note(format!("{} selected. Hide before deleting. Bulk deletion requires a single project.",m.selected.len()))).child(actions);
            }
            for &(i, j) in matches.iter().skip(page * 25).take(25) {
                let p = &s.projects[i];
                let x = &p.sessions[j];
                let id = x.id.clone();
                let session = x.clone();
                let job = json!({"action":"export","id":id,"projectId":p.id});
                let status = if m.kept.contains(&id) {
                    "Kept"
                } else if m.protected.contains(&id) {
                    "Protected"
                } else if m.hidden.contains(&id) {
                    "Hidden"
                } else {
                    &x.status
                };
                let date=chrono::DateTime::from_timestamp_millis(x.updated_at as i64).map(|d|d.format("%b %d, %Y").to_string()).unwrap_or_default();
                let info=col().grow(1.).min_w(0.).gap(5.)
                    .child(text(&x.title).font(rune::TextStyle::new(12.,500.).lh(20.)).color(t.text).w_full().wrap())
                    .child(text(format!("#{} · {status} · {date}",p.name)).font(dialogs::font(10.)).color(t.subtle).w_full().wrap());
                let item=if crate::responsive::small(s){col()}else{row().center_y()};
                body = body.child(item.w_full().gap(12.).py(12.).border_sides([1.,0.,0.,0.],t.rule)
                    .child(info).child(
                        row().gap(6.).flex_wrap()
                            .child(action(
                                s,
                                &format!("select-{id}"),
                                if m.selected.contains(&id) {
                                    "Deselect"
                                } else {
                                    "Select"
                                },
                                move |s, _| {
                                    if !s.retention.selected.remove(&id) {
                                        s.retention.selected.insert(id.clone());
                                    }
                                },
                            ))
                            .child(action(
                                s,
                                &format!("export-{}", x.id),
                                "Export",
                                move |s, _| send(s, job.clone()),
                            ))
                            .child(action(
                                s,
                                &format!("open-{}", x.id),
                                "Open",
                                move |s, tx| {
                                    if s.retention.hidden.contains(&session.id) {
                                        send(s, json!({"action":"restore","ids":[session.id]}))
                                    }
                                    crate::open_thread(s, session.clone(), tx)
                                },
                            )),
                    ));
            }
        }
    }
    let small=crate::responsive::small(s);
    col().key("retention-workspace").grow(1.).min_w(0.).h_full().padding(1.).fill(t.surface).radius(14.).clip_rounded(14.).border(1.,t.rule)
        .child(row().key("retention-header").w_full().h(90.).px(if small{12.}else{24.}).gap(12.).center_y().border_sides([0.,0.,1.,0.],t.rule)
            .child(col().grow(1.).min_w(0.).gap(6.)
                .child(row().center_y().gap(7.).child(el().size(24.,24.).radius(7.).fill(crate::appearance::mix(t.accent,t.surface,0.09)).center().child(text("#").font(dialogs::font(14.)).color(t.ink)))
                    .child(text("Threads").font(dialogs::font(11.)).color(t.subtle)))
                .child(text("Conversation manager").font(rune::TextStyle::new(14.,500.).lh(21.7)).color(t.text).w_full().truncate()))
            .child(crate::schedule_ui::action(s,"retention-close","Back to threads",None,"outline",close)))
        .child(col().key("retention-document").w_full().grow(1.).min_h(0.).px(if small{20.}else{48.}).py(32.).items_center().scroll(rune::ScrollSpec::default()).child(body))
}

#[cfg(test)]
mod tests {
    #[test]
    fn indexed_pages_track_protection_changes_and_inventory_replacement() {
        let mut s = crate::initial();
        let mut project: crate::client::Project = serde_json::from_value(serde_json::json!({
            "id":"p", "name":"Project", "sessions":[{"id":"old", "title":"Old", "status":"idle"}]
        })).unwrap();
        let template = project.sessions[0].clone();
        project.sessions = (0..5000).rev().map(|i| crate::client::Session {
            id: format!("s{i}"), updated_at: i, ..template.clone()
        }).collect();
        s.projects = vec![project];
        s.retention.project = Some("p".into());
        s.retention.only_hidden = true;
        s.retention.update_view(&serde_json::json!({"hidden":["s42", "s150"]}));
        assert_eq!(super::matches(&s), &[(0,4957),(0,4849)]);
        s.retention.update_view(&serde_json::json!({"hidden":["s50", "s51"], "protected":["s51"]}));
        let mut rt = rune::Runtime::new(s, crate::ui::view, (1280.,900.), rune::Env::new(true, 1.));
        rt.update(super::select_eligible);
        assert_eq!(rt.state.retention.selected, std::collections::HashSet::from(["s50".to_string()]));
        rt.state.projects[0].sessions.clear();
        rt.state.retention.inventory_changed();
        assert!(super::matches(&rt.state).is_empty());
    }

    #[test]
    fn demo_never_starts_retention_work() {
        let mut s = crate::initial();
        s.demo = true;
        super::send(&mut s, serde_json::json!({"action":"sync"}));
        assert!(!s.retention.busy);
    }
    #[test]
    fn cancel_policy_dialog_preserves_filter_and_discards_authorization() {
        let mut s = crate::initial();
        s.demo = true;
        s.retention.open = true;
        s.retention.project = Some("filter".into());
        s.retention.update_view(&serde_json::json!({"revision":5, "policy":{"days":30,"deleteDays":60,"enabled":true,"projectId":null}}));
        let mut rt = rune::Runtime::new(s, crate::ui::view, (1280.,900.), rune::Env::new(true, 1.));
        rt.frame(0.);
        rt.update(super::open_settings);
        rt.frame(0.);
        assert!(rt.presented("retention-settings-frame").is_some());
        assert!(rt.state.retention.policy_project.is_none());
        rt.state.retention.confirm = rune::TextEdit::new("DELETE");
        rt.key(rune::Key::Escape.into());
        rt.frame(0.);
        assert!(!rt.state.retention.settings);
        assert!(rt.state.retention.confirm.text.is_empty());
        assert_eq!(rt.state.retention.project.as_deref(), Some("filter"));
        assert!(rt.presented("retention-query").is_some());
    }

    #[test]
    fn manager_uses_document_host_and_returns_to_threads() {
        let mut s = crate::initial();
        s.demo = true;
        s.retention.open = true;
        let mut rt =
            rune::Runtime::new(s, crate::ui::view, (1280., 900.), rune::Env::new(true, 1.));
        rt.frame(0.);
        assert!(rt.presented("retention-query").is_some());
        assert!(rt.presented("retention-document").is_some());
        assert!(!rt.state.conversation_visible());
        rt.update(super::close);
        rt.frame(0.);
        assert!(!rt.state.retention.open);
    }
}
