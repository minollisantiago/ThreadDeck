//! Browse backend-machine folders one level at a time; register only on confirmation.
use crate::{State, client::{self, Project}, session_controls::button};
use rune::{El, Latest, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Entry { name: String, directory: String, repository: bool, registered: Option<Project> }
#[derive(Deserialize)]
pub struct Listing { directory: String, parent: Option<String>, entries: Vec<Entry>, registered: Option<Project>, locations: Vec<String>, guilds: Vec<String> }
pub enum ResultData { Browse(Listing), Registered(Project) }
pub struct Browser {
    pub open: bool, pub worker: Latest<(u64, Result<ResultData, String>)>,
    data: Option<Listing>, path: TextEdit, guild: Option<String>, revision: u64,
    busy: bool, registering: bool, confirm: bool, uncertain: bool, error: Option<String>, status: String,
}
impl Browser {
    pub fn new() -> Self { Self { open: false, worker: Latest::default(), data: None, path: TextEdit::new(""), guild: None,
        revision: 0, busy: false, registering: false, confirm: false, uncertain: false, error: None, status: String::new() } }
}
fn browse(s: &mut State, directory: String) {
    if s.project_browser.busy || s.demo { return; }
    s.project_browser.revision += 1; s.project_browser.busy = true; s.project_browser.confirm = false;
    s.project_browser.data = None;
    s.project_browser.error = None; s.project_browser.status = "Reading folders on the Kimaki machine…".into();
    let revision = s.project_browser.revision;
    s.project_browser.worker.request((s.port, directory, revision), |(port, directory, revision)| {
        let query = percent_encoding::percent_encode(directory.as_bytes(), percent_encoding::NON_ALPHANUMERIC);
        let result = client::get(port, &format!("/api/projects/browse?directory={query}"))
            .and_then(|v| serde_json::from_value(v).map(ResultData::Browse).map_err(|e| e.to_string()));
        (revision, result)
    });
}
pub fn open(s: &mut State, tx: &mut Tx) {
    s.project_browser.open = true;
    if !s.project_browser.busy { browse(s, s.project_browser.path.text.clone()); }
    tx.focus("project-directory", true);
}
fn register(s: &mut State) {
    if s.project_browser.busy || !s.project_browser.confirm || s.project_browser.uncertain || s.project_browser.error.is_some() || s.demo { return; }
    let Some(data) = &s.project_browser.data else { return; };
    if data.registered.is_some() || data.guilds.len() > 1 && s.project_browser.guild.is_none() { return; }
    let directory = data.directory.clone(); let guild = s.project_browser.guild.clone();
    s.project_browser.busy = true; s.project_browser.registering = true; s.project_browser.confirm = false;
    s.project_browser.error = None; s.project_browser.status = "Registering folder · this may create a Discord project channel…".into();
    let revision = s.project_browser.revision;
    s.project_browser.worker.request((s.port, directory, guild, revision), |(port, directory, guild, revision)| {
        let mut input = serde_json::json!({ "directory": directory });
        if let Some(guild) = guild { input["guild"] = guild.into(); }
        let result = client::post(port, "/api/projects/register", &input)
            .and_then(|v| serde_json::from_value::<Project>(v).map_err(|e| e.to_string()))
            .and_then(|project| if crate::identity::valid_id(&project.id) { Ok(ResultData::Registered(project)) } else { Err("Registration returned an invalid project ID".into()) });
        (revision, result)
    });
}
pub fn poll(s: &mut State) -> bool {
    let Some((revision, result)) = s.project_browser.worker.take() else { return false; };
    if revision != s.project_browser.revision { return false; }
    let was_registering = s.project_browser.registering;
    s.project_browser.busy = false; s.project_browser.registering = false;
    match result {
        Ok(ResultData::Browse(mut data)) => {
            data.entries.truncate(500);
            s.project_browser.path = TextEdit::new(data.directory.clone());
            if !s.project_browser.guild.as_ref().is_some_and(|guild| data.guilds.contains(guild)) { s.project_browser.guild = (data.guilds.len() == 1).then(|| data.guilds[0].clone()); }
            if data.registered.is_some() { s.project_browser.uncertain = false; }
            s.project_browser.status = if s.project_browser.uncertain { "Registration may have completed. Folder is not yet confirmed registered; refresh before attempting again.".into() }
                else { format!("{} folders · one level only · no agent started", data.entries.len()) };
            s.project_browser.data = Some(data);
        }
        Ok(ResultData::Registered(project)) => {
            s.project_browser.uncertain = false;
            s.project_browser.status = format!("Registered {} · no agent started", project.name);
            if let Some(data) = &mut s.project_browser.data { data.registered = Some(project); }
            crate::refresh(s);
        }
        Err(error) => {
            if was_registering { s.project_browser.uncertain = true; }
            s.project_browser.error = Some(if was_registering { format!("Registration acknowledgement unavailable: {error}. It may have completed. Refresh this folder to check; never retry automatically.") } else { format!("Could not browse this folder: {error}") });
            s.project_browser.status.clear();
        }
    }
    true
}
pub fn modal(s: &State) -> El {
    if !s.project_browser.open { return el(); } let t = s.preferences.theme(); let b = &s.project_browser;
    let font = TextStyle::new(11.0, 400.0).lh(19.8);
    let mut content = col().key("project-browser").w_full().max_w(760.0).max_h(600.0).scroll(ScrollSpec::default()).padding(20.0).gap(12.0).radius(12.0).fill(t.surface).border(1.0, t.rule)
        .child(row().w_full().gap(8.0).center_y().child(text("Discover projects").font(TextStyle::new(16.0, 500.0)).color(t.text).grow(1.0))
            .child(button(s, "project-browser-close", "Close browser", |s, _| s.project_browser.open = false)))
        .child(text("Folders are on the machine running Kimaki, not this window’s operating system. Browsing never starts an agent or registers a folder.").font(font).color(t.subtle).w_full().wrap())
        .child(row().w_full().gap(8.0).child(text_input(&b.path, font).key("project-directory").label("Absolute folder path on the Kimaki machine").placeholder("Absolute folder path…", t.subtle)
            .color(t.text).grow(1.0).min_w(0.0).h(36.0).padding(8.0).fill(t.row).radius(6.0).focus_ring(2.0, 2.0, t.ink).single_line().disabled(b.busy)
            .on_edit(|s: &mut State| &mut s.project_browser.path).on_submit(|s: &mut State, _: &mut Tx| browse(s, s.project_browser.path.text.clone())))
            .child(button(s, "project-browse", "Browse / refresh", |s, _| browse(s, s.project_browser.path.text.clone())).disabled(b.busy)));
    if let Some(error) = &b.error { content = content.child(text(error.clone()).key("project-browser-error").role("alert").font(font).color(t.danger).w_full().wrap()); }
    content = content.child(text(b.status.clone()).key("project-browser-status").role("status").font(font).color(t.subtle).w_full().wrap());
    if let Some(data) = &b.data {
        let mut locations = row().w_full().gap(8.0);
        if let Some(parent) = &data.parent { let path = parent.clone(); locations = locations.child(button(s, "project-parent", "Parent folder", move |s, _| browse(s, path.clone())).disabled(b.busy)); }
        for (i, location) in data.locations.iter().take(3).enumerate() { let path = location.clone(); locations = locations.child(button(s, &format!("project-location-{i}"), &format!("Location {}", i + 1), move |s, _| browse(s, path.clone())).help(location).disabled(b.busy)); }
        content = content.child(locations);
        if data.entries.is_empty() { content = content.child(text("No visible subfolders. Register this folder or enter another path.").key("project-folders-empty").font(font).color(t.subtle).w_full().wrap()); }
        else { content = content.child(col().key("project-folder-scroll").w_full().h(180.0).scroll(ScrollSpec::default())
            .child(col().w_full().growth(rune::GrowthSpec::default()).virtual_rows(data.entries.len(), 44.0, |_: &State, i| format!("project-folder-{i}").into(), |s: &State, i| {
                let entry = &s.project_browser.data.as_ref().unwrap().entries[i]; let path = entry.directory.clone();
                let label = format!("{}{}{}", entry.name, if entry.repository { " · repository" } else { "" }, if entry.registered.is_some() { " · registered" } else { "" });
                let t = s.preferences.theme();
                el().key(format!("project-folder-{i}")).role("button").label(&label).help(&entry.directory).focusable(true).w_full().h(40.0).px(10.0).radius(8.0).center_y().hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
                    .child(text(label).font(TextStyle::new(11.0, 400.0)).color(t.ink).w_full().truncate()).disabled(s.project_browser.busy).on_press(move |s: &mut State, _: &mut Tx| browse(s, path.clone()))
            }))); }
        if let Some(project) = &data.registered {
            content = content.child(text(format!("Already registered: {}", project.name)).key("project-registered").role("status").font(font).color(t.ink).w_full().wrap());
        } else {
            if data.guilds.len() > 1 {
                let mut servers = col().w_full().gap(6.0).child(text("Choose the Discord server for this project").font(font).color(t.text));
                for (i, guild) in data.guilds.iter().enumerate() { let id = guild.clone(); servers = servers.child(button(s, &format!("project-guild-{i}"), guild, move |s, _| s.project_browser.guild = Some(id.clone())).checked(b.guild.as_ref() == Some(guild)).disabled(b.busy)); }
                content = content.child(servers);
            }
            if b.confirm {
                content = content.child(text(format!("Register {} with Kimaki? This may create a Discord project channel. No prompt will be sent.", data.directory)).key("project-register-confirmation").role("alert").font(font).color(t.text).w_full().wrap())
                    .child(row().gap(8.0).child(button(s, "project-register-confirm", "Confirm registration", |s, _| register(s)).disabled(b.busy || b.uncertain))
                        .child(button(s, "project-register-cancel", "Cancel registration", |s, _| s.project_browser.confirm = false)));
            } else {
                content = content.child(button(s, "project-register", "Register this folder…", |s, tx| { s.project_browser.confirm = true; tx.focus("project-register-cancel", true); }).disabled(b.busy || b.uncertain || data.guilds.len() > 1 && b.guild.is_none()));
            }
        }
    }
    el().key("project-browser-dialog").role("dialog").label("Discover and register projects").absolute(0.0, 0.0).w_full().h_full().padding(24.0).center().fill(crate::appearance::hex("#000000").alpha(0.6))
        .focus_return("discover-projects").modal_tx(true, |s: &mut State, _: &mut Tx| s.project_browser.open = false).child(content)
}

#[cfg(test)] mod tests {
    #[test] fn folder_listing_renders_virtual_rows_and_explicit_registration_controls() {
        let mut s = crate::initial(); s.demo = true; s.project_browser.open = true;
        s.project_browser.data = Some(serde_json::from_value(serde_json::json!({
            "directory": "/srv/projects", "parent": "/srv", "registered": null,
            "locations": ["/srv/projects"], "guilds": ["100000000000000999"],
            "entries": [{"name": "repo", "directory": "/srv/projects/repo", "repository": true, "registered": null}]
        })).unwrap());
        let mut rt = rune::Runtime::new(s, |s, _| super::modal(s), (1080.0, 680.0), rune::Env::new(true, 1.0));
        for _ in 0..3 { rt.frame(0.016); }
        assert!(rt.find("project-folder-0").is_some()); assert!(rt.find("project-register").is_some());
        assert!(rt.find("project-register-confirm").is_none()); assert!(rt.state.composer.outgoing.is_empty());
    }
}
