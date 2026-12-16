//! Browse backend-machine folders one level at a time; register only on confirmation.
use crate::{State, client::{self, Project}, dialogs};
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
fn close(s:&mut State,_:&mut Tx){if !s.project_browser.registering{s.project_browser.open=false;}}
fn button(s:&State,key:&str,label:&str,callback:impl Fn(&mut State,&mut Tx)+'static)->El{
    sized_button(s,key,label,15.0,s.preferences.theme().text,callback)
}
fn sized_button(s:&State,key:&str,label:&str,size:f32,color:rune::Color,callback:impl Fn(&mut State,&mut Tx)+'static)->El{
    let t=s.preferences.theme();dialogs::press(el().key(key).role("button").label(label).focusable(true).px(12.0).py(8.0).radius(6.0).border(1.0,t.rule).center().hover_fill(t.row).focus_ring(2.0,2.0,t.ink)
        .child(text(label).font(dialogs::font(size)).color(color)),callback)
}
pub fn modal(s: &State,viewport:(f32,f32)) -> El {
    if !s.project_browser.open { return el(); } let t = s.preferences.theme(); let b = &s.project_browser;
    let font = TextStyle::new(12.0, 400.0).lh(19.2);
    let mut content = dialogs::frame(s,"project-browser",700.0).h(660.0_f32.min(viewport.1*0.8))
        .child(row().key("project-browser-heading").w_full().padding(20.0).gap(12.0).center_y().border_sides([0.0,0.0,1.0,0.0],t.rule)
            .child(text("Add a project").font(TextStyle::new(14.0,700.0).lh(21.7)).color(t.text).grow(1.0))
            .child(dialogs::close_button(s,"project-browser-close","Close project browser",close).disabled(b.registering)))
        .child(text("Browse folders on the machine running Kimaki. Adding a project creates its Discord channel; your first prompt starts the session.").font(font).color(t.subtle).w_full().px(20.0).pt(16.0).wrap())
        .child(row().key("project-browser-path").w_full().px(20.0).my(12.0).gap(8.0).center_y()
            .child(text_input(&b.path,dialogs::font(15.0)).key("project-directory").label("Absolute folder path on the Kimaki machine").placeholder("Absolute folder path…", t.subtle)
                .color(t.text).grow(1.0).min_w(0.0).h(43.25).padding(9.0).fill(t.ground).border(1.0,t.rule).radius(6.0).focus_ring(1.0,-1.0,t.ink.alpha(0.28)).single_line().disabled(b.busy)
                .on_edit(|s: &mut State| &mut s.project_browser.path).on_submit(|s: &mut State, _: &mut Tx| browse(s, s.project_browser.path.text.clone())))
            .child(button(s,"project-browse","Go",|s,_|browse(s,s.project_browser.path.text.clone())).disabled(b.busy||b.path.text.trim().is_empty()))
            .child(el().key("project-refresh").role("button").label("Refresh folders").focusable(true).size(41.0,43.25).radius(6.0).border(1.0,t.rule).hover_fill(t.row).center().focus_ring(2.0,2.0,t.ink)
                .child(dialogs::glyph("RefreshCw",15.0,t.text)).disabled(b.busy).on_press(|s:&mut State,_:&mut Tx|browse(s,s.project_browser.path.text.clone()))));
    let mut body=col().key("project-browser-content").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default());
    if let Some(error) = &b.error { body = body.child(crate::accent_card::frame("project-browser-error",8.0,t.surface,t.accent).mx(20.0).px(12.0).py(8.0).role("alert").child(text(error).font(font).color(t.text).w_full().wrap())); }
    if b.busy&&!b.registering {let mut loading=col().key("project-folders-loading").role("status").label("Loading folders").w_full().px(12.0).py(8.0);
        for i in 0..6{loading=loading.child(row().w_full().px(14.0).py(16.0).gap(12.0).center_y().a11y_hidden().child(el().size(24.0,24.0).radius(5.0).fill(t.row)).child(col().grow(1.0).gap(10.0).child(el().w(180.0+(i%3)as f32*30.0).h(10.0).fill(t.row).radius(3.0)).child(el().w(110.0).h(7.0).fill(t.row).radius(3.0))));}body=body.child(loading);}
    if let Some(data) = &b.data {
        let mut locations = row().w_full().px(20.0).pb(12.0).gap(6.0).flex_wrap();
        for (i, location) in data.locations.iter().take(3).enumerate() { let path = location.clone(); locations = locations.child(sized_button(s, &format!("project-location-{i}"), location,10.0,t.subtle, move |s, _| browse(s, path.clone())).help(location).disabled(b.busy)); }
        body = body.child(locations);
        if let Some(parent)=&data.parent{let path=parent.clone();body=body.child(col().px(12.0).w_full().child(col().key("project-parent").role("button").label("Parent folder").focusable(true).w_full().px(14.0).py(14.0).gap(7.0).radius(7.0).hover_fill(t.row).focus_ring(2.0,2.0,t.ink)
            .child(text("..").font(TextStyle::new(13.0,500.0).lh(20.15)).color(t.text)).child(text("Parent folder").font(dialogs::font(11.0)).color(t.subtle)).disabled(b.busy).on_press(move|s:&mut State,_:&mut Tx|browse(s,path.clone()))));}
        if data.entries.is_empty() { body = body.child(text("No visible subfolders. You can use this folder or enter another path.").key("project-folders-empty").font(font).color(t.subtle).w_full().padding(20.0).wrap()); }
        else { body = body.child(col().key("project-folder-scroll").w_full().px(12.0)
            .child(col().w_full().growth(rune::GrowthSpec::default()).virtual_rows(data.entries.len(), 72.2, |_: &State, i| format!("project-folder-{i}").into(), |s: &State, i| {
                let entry = &s.project_browser.data.as_ref().unwrap().entries[i]; let path = entry.directory.clone();
                let label = format!("{} · {}", entry.name, if entry.registered.is_some(){"Already registered"}else if entry.repository{"Git repository"}else{"Folder"});
                let t = s.preferences.theme();
                col().key(format!("project-folder-{i}")).role("button").label(&label).help(&entry.directory).focusable(true).w_full().py(14.0).px(14.0).gap(7.0).radius(7.0).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
                    .child(row().w_full().gap(8.0).center_y().child(dialogs::glyph(if entry.repository{"GitBranch"}else{"Folder"},15.0,t.text)).child(text(&entry.name).font(TextStyle::new(13.0,500.0).lh(20.15)).color(t.text).grow(1.0).min_w(0.0).truncate()))
                    .child(text(if entry.registered.is_some(){"Already registered"}else if entry.repository{"Git repository"}else{"Folder"}).font(dialogs::font(11.0)).color(t.subtle)).disabled(s.project_browser.busy).on_press(move |s: &mut State, _: &mut Tx| browse(s, path.clone()))
            }))); }
        if let Some(project) = &data.registered {
            body = body.child(text(format!("Already registered: {}", project.name)).key("project-registered").role("status").font(font).color(t.ink).w_full().px(20.0).py(12.0).wrap());
        } else {
            if data.guilds.len() > 1 {
                let mut servers = col().w_full().gap(6.0).child(text("Choose the Discord server for this project").font(font).color(t.text));
                for (i, guild) in data.guilds.iter().enumerate() { let id = guild.clone(); servers = servers.child(button(s, &format!("project-guild-{i}"), guild, move |s, _| s.project_browser.guild = Some(id.clone())).checked(b.guild.as_ref() == Some(guild)).disabled(b.busy)); }
                body = body.child(servers.px(20.0));
            }
            if b.confirm {
                body = body.child(col().w_full().padding(20.0).gap(12.0).child(text(format!("Register {} with Kimaki? This may create a Discord project channel. No prompt will be sent.", data.directory)).key("project-register-confirmation").role("alert").font(font).color(t.text).w_full().wrap())
                    .child(row().gap(8.0).child(button(s, "project-register-confirm", "Confirm registration", |s, _| register(s)).disabled(b.busy || b.uncertain))
                        .child(button(s, "project-register-cancel", "Cancel registration", |s, _| s.project_browser.confirm = false))));
            }
        }
    }
    let mut footer=row().key("project-browser-footer").w_full().px(20.0).py(14.0).gap(12.0).center_y().border_sides([1.0,0.0,0.0,0.0],t.rule)
        .child(text(if b.busy{if b.registering{"Registering project…"}else{"Loading folders…"}}else{b.data.as_ref().map_or("Choose a folder",|d|d.directory.as_str())}).key("project-browser-status").role("status").font(dialogs::font(11.0)).color(t.subtle).grow(1.0).min_w(0.0).truncate());
    if let Some(project)=b.data.as_ref().and_then(|d|d.registered.as_ref()){let id=project.id.clone();footer=footer.child(sized_button(s,"project-start-session","Start session here",11.0,t.ink,move|s,tx|{s.project_browser.open=false;crate::project_create::open(s,&id,tx);}).disabled(b.busy||!s.projects.iter().any(|p|p.id==project.id)));}
    else{footer=footer.child(sized_button(s,"project-register","Add project…",11.0,t.ink,|s,tx|{s.project_browser.confirm=true;tx.focus("project-register-cancel",true);}).disabled(b.busy||b.uncertain||b.confirm||b.error.is_some()||b.data.as_ref().is_none_or(|d|d.guilds.len()>1&&b.guild.is_none())));}
    content=content.child(body).child(footer);
    dialogs::top("project-browser-dialog","Discover and register projects","discover-projects",viewport,close).child(content)
}

#[cfg(test)] mod tests {
    #[test] fn folder_listing_renders_virtual_rows_and_explicit_registration_controls() {
        let mut s = crate::initial(); s.demo = true; s.project_browser.open = true;
        s.project_browser.data = Some(serde_json::from_value(serde_json::json!({
            "directory": "/srv/projects", "parent": "/srv", "registered": null,
            "locations": ["/srv/projects"], "guilds": ["100000000000000999"],
            "entries": [{"name": "repo", "directory": "/srv/projects/repo", "repository": true, "registered": null}]
        })).unwrap());
        let mut rt = rune::Runtime::new(s, |s, cx| super::modal(s,cx.window_size()), (1080.0, 680.0), rune::Env::new(true, 1.0));
        for _ in 0..3 { rt.frame(0.016); }
        assert!(rt.find("project-folder-0").is_some()); assert!(rt.find("project-register").is_some());
        assert!(rt.find("project-register-confirm").is_none()); assert!(rt.state.composer.outgoing.is_empty());
        let rect=rt.presented("project-browser").unwrap().0;assert_eq!(rect[2],700.0);assert!((rect[1]-54.4).abs()<0.1);assert_eq!(rect[3],544.0);
        let(x,y)=rt.find("project-register").unwrap();rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        assert!(rt.state.project_browser.confirm);assert!(!rt.state.project_browser.registering);assert!(rt.find("project-register-confirm").is_some());
    }
}
