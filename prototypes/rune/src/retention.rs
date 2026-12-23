//! Shared retention decisions live on ThreadDeck. Only local protections and
//! ephemeral UI state belong to the native client.
use crate::{
    State,
    client::{self, Session},
    dialogs,
};
use rune::{El, Latest, TextEdit, Tx, col, el, row, text, text_input};
use serde_json::{Value, json};
use std::{collections::HashSet, time::Duration};

pub struct Manager {
    pub worker: Latest<(String, Result<Value, String>)>,
    busy: bool,
    pub open: bool,
    next: f64,
    view: Value,
    hidden: HashSet<String>,
    query: TextEdit,
    confirm: TextEdit,
    days: TextEdit,
    delete_days: TextEdit,
    project: Option<String>,
    only_hidden: bool,
    page: usize,
    settings: bool,
    selected: HashSet<String>,
    plans: Vec<Value>,
    copies: Option<Vec<Value>>,
    message: String,
}
impl Manager {
    pub fn new() -> Self {
        Self {
            worker: Latest::default(),
            busy: false,
            open: false,
            next: 0.,
            view: Value::Null,
            hidden: HashSet::new(),
            query: TextEdit::new(""),
            confirm: TextEdit::new(""),
            days: TextEdit::new("30"),
            delete_days: TextEdit::new("60"),
            project: None,
            only_hidden: false,
            page: 0,
            settings: false,
            selected: HashSet::new(),
            plans: vec![],
            copies: None,
            message: String::new(),
        }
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
    if s.demo || s.retention.busy || jobs.is_empty() {
        return;
    }
    s.retention.busy = true;
    s.retention.worker.request((s.port, jobs), |(port, jobs)| {
        let action = jobs[0]["action"].as_str().unwrap_or_default().to_owned();
        let mut results = vec![];
        for mut job in jobs {
            if action == "sync" {
                match crate::draft_store::Store::protected_drafts() {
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
                    m.hidden = value["hidden"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect();
                    m.view = value.clone();
                    if action != "sync" {
                        m.message = "Changes saved".into();
                        m.selected.clear();
                        m.settings = false;
                        m.confirm = TextEdit::new("");
                    }
                } else {
                    match action.as_str() {
                        "backups" => m.copies = value.as_array().cloned(),
                        "preview" => {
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
    s.retention.open = true;
    s.retention.next = 0.;
    tx.focus("retention-query", true);
    tx.request_poll();
}
fn close(s: &mut State, _: &mut Tx) {
    let m = &mut s.retention;
    m.open = false;
    m.plans.clear();
    m.copies = None;
    m.settings = false;
    m.selected.clear();
    m.confirm = TextEdit::new("");
}
fn input(s: &State, edit: &TextEdit, key: &str, label: &str) -> El {
    let t = s.preferences.theme();
    text_input(edit, dialogs::font(14.))
        .key(key)
        .label(label)
        .placeholder(label, t.subtle)
        .single_line()
        .h(36.)
        .w_full()
        .px(10.)
        .color(t.text)
        .fill(t.surface)
        .border(1., t.rule)
        .radius(6.)
        .focus_ring(2., 1., t.ink)
}
fn action(s: &State, key: &str, label: &str, cb: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    dialogs::action(s, key, label, false, false, cb).disabled(s.retention.busy)
}
fn contains(data: &Value, id: &str) -> bool {
    data.as_array().is_some_and(|v| v.iter().any(|k| k == id))
}
fn policy(s: &mut State, enabled: bool, delete: bool) {
    let m = &s.retention;
    let project = if delete { m.project.clone() } else { None };
    if delete && (project.is_none() || m.confirm.text != "DELETE") {
        s.retention.message = "Choose a project and type DELETE".into();
        return;
    }
    send(
        s,
        json!({"action":"policy","revision":m.view["revision"],"confirmation":m.confirm.text,"policy":{"enabled":enabled,"days":m.days.text.parse::<u32>().ok(),"deleteDays":m.delete_days.text.parse::<u32>().ok(),"projectId":project}}),
    );
}
pub fn modal(s: &State, viewport: (f32, f32)) -> El {
    let m = &s.retention;
    if !m.open {
        return el();
    }
    let t = s.preferences.theme();
    let note = |label: String| {
        text(label)
            .font(dialogs::font(13.))
            .color(t.muted)
            .w_full()
            .wrap()
    };
    let mut body = col().w_full().gap(10.).padding(18.).child(
        row()
            .w_full()
            .center_y()
            .child(
                text("Manage conversations")
                    .font(dialogs::font(19.))
                    .color(t.text)
                    .grow(1.),
            )
            .child(dialogs::close_button(s, "retention-close", "Close", close)),
    );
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
        body=body.child(confirm()).child(row().flex_wrap().child(action(s,"cancel-removal","Cancel",|s,_|s.retention.plans.clear())).child(dialogs::action(s,"confirm-removal","Delete permanently",false,true,|s,_|{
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
            row()
                .flex_wrap()
                .child(action(
                    s,
                    "retention-project",
                    project.map_or("All projects", |p| p.name.as_str()),
                    |s, _| {
                        let next = s
                            .retention
                            .project
                            .as_ref()
                            .and_then(|id| s.projects.iter().position(|p| p.id == *id))
                            .map_or(0, |i| i + 1);
                        s.retention.project = s.projects.get(next).map(|p| p.id.clone());
                        s.retention.page = 0;
                        s.retention.selected.clear();
                        s.retention.confirm = TextEdit::new("");
                    },
                ))
                .child(action(
                    s,
                    "retention-settings",
                    if m.settings {
                        "Back"
                    } else {
                        "Retention settings"
                    },
                    |s, _| {
                        let m = &mut s.retention;
                        m.settings = !m.settings;
                        m.confirm = TextEdit::new("");
                        m.days = TextEdit::new(m.view["policy"]["days"].to_string());
                        m.delete_days = TextEdit::new(m.view["policy"]["deleteDays"].to_string());
                    },
                ))
                .child(action(s, "retention-exports", "Exports", |s, _| {
                    send(s, json!({"action":"backups"}))
                })),
        );
        if m.settings {
            let p = &m.view["policy"];
            body=body.child(note(format!("Hiding enabled: {} · Automatic deletion project: {}. Both ages count from last work. Restore resets the interval. At least one day hidden before auto-removal.",p["enabled"],p["projectId"].as_str().unwrap_or("Off"))))
                .child(note("Hide after (days)".into())).child(input(s,&m.days,"hide-days","Hide days").on_edit(|s:&mut State|&mut s.retention.days))
                .child(note("Delete after (days)".into())).child(input(s,&m.delete_days,"delete-days","Delete days").on_edit(|s:&mut State|&mut s.retention.delete_days))
                .child(row().flex_wrap().child(action(s,"hide-only","Save hide only",|s,_|policy(s,true,false))).child(action(s,"disable-policy","Disable both",|s,_|policy(s,false,false))))
                .child(note("Choose one project above and type DELETE to remove hidden OpenCode sessions and children. Discord stays. Transcript exports provide limited recovery.".into())).child(confirm())
                .child(action(s,"enable-removal","Enable automatic deletion",|s,_|policy(s,true,true)).disabled(m.busy||project.is_none()||m.confirm.text!="DELETE"));
        } else {
            let query = m.query.text.to_lowercase();
            let mut matches: Vec<_> = s
                .projects
                .iter()
                .filter(|p| m.project.as_ref().is_none_or(|id| id == &p.id))
                .flat_map(|p| p.sessions.iter().map(move |x| (p, x)))
                .filter(|(p, x)| {
                    (!m.only_hidden || m.hidden.contains(&x.id))
                        && format!("{} {}", p.name, x.title)
                            .to_lowercase()
                            .contains(&query)
                })
                .collect();
            matches.sort_by_key(|(_, x)| x.updated_at);
            let page = m.page.min(matches.len().saturating_sub(1) / 25);
            body = body
                .child(
                    input(s, &m.query, "retention-query", "Search title or project").on_edit(
                        |s: &mut State| {
                            s.retention.page = 0;
                            s.retention.selected.clear();
                            &mut s.retention.query
                        },
                    ),
                )
                .child(note(format!(
                    "{} matches · {} hidden · Oldest first",
                    matches.len(),
                    m.hidden.len()
                )))
                .child(
                    row()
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
                let ids: HashSet<_> = matches
                    .iter()
                    .filter(|(_, x)| !contains(&m.view["protected"], &x.id))
                    .map(|(_, x)| x.id.clone())
                    .collect();
                body = body.child(action(
                    s,
                    "retention-select",
                    "Select all eligible matches",
                    move |s, _| s.retention.selected = ids.clone(),
                ));
            }
            if !m.selected.is_empty() {
                let mut actions =
                    row()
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
                let jobs: Vec<_> = matches
                    .iter()
                    .filter(|(_, x)| m.selected.contains(&x.id) && m.hidden.contains(&x.id))
                    .map(|(p, x)| json!({"action":"preview","id":x.id,"projectId":p.id}))
                    .collect();
                if jobs.len() == m.selected.len() && (jobs.len() == 1 || project.is_some()) {
                    actions = actions.child(action(
                        s,
                        "review-removal",
                        "Review deletion…",
                        move |s, _| request(s, jobs.clone()),
                    ));
                }
                body=body.child(note(format!("{} selected. Hide before deleting. Bulk deletion requires a single project.",m.selected.len()))).child(actions);
            }
            for (p, x) in matches.into_iter().skip(page * 25).take(25) {
                let id = x.id.clone();
                let session = x.clone();
                let job = json!({"action":"export","id":id,"projectId":p.id});
                let status = if contains(&m.view["kept"], &id) {
                    "Kept"
                } else if contains(&m.view["protected"], &id) {
                    "Protected"
                } else if m.hidden.contains(&id) {
                    "Hidden"
                } else {
                    &x.status
                };
                body = body
                    .child(note(format!("{} · {} · {status}", p.name, x.title)))
                    .child(
                        row()
                            .flex_wrap()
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
                                    close(s, tx);
                                    crate::open_thread(s, session.clone(), tx)
                                },
                            )),
                    );
            }
        }
    }
    dialogs::overlay(
        "retention-modal",
        "Manage conversations",
        "manage-conversations",
        close,
    )
    .child(
        dialogs::frame(s, "retention-panel", 710.)
            .child(dialogs::scroll_body(body, viewport.1 - 48.)),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn demo_never_starts_retention_work() {
        let mut s = crate::initial();
        s.demo = true;
        super::send(&mut s, serde_json::json!({"action":"sync"}));
        assert!(!s.retention.busy);
    }
    #[test]
    fn manager_renders_over_sidebar() {
        let mut s = crate::initial();
        s.demo = true;
        s.retention.open = true;
        let mut rt =
            rune::Runtime::new(s, crate::ui::view, (1280., 900.), rune::Env::new(true, 1.));
        rt.frame(0.);
        assert!(rt.presented("retention-query").is_some());
    }
}
