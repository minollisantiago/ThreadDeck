//! Inline project creation and one-level folder discovery on the Kimaki host.
use crate::{
    State,
    client::{self, Project},
    dialogs, shell,
};
use rune::{El, Latest, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use serde::Deserialize;

#[derive(Deserialize)]
struct Entry {
    name: String,
    directory: String,
    registered: Option<Project>,
}
#[derive(Deserialize)]
pub struct Listing {
    directory: String,
    parent: Option<String>,
    entries: Vec<Entry>,
    registered: Option<Project>,
    locations: Vec<String>,
    guilds: Vec<String>,
}
pub enum ResultData {
    Browse(Listing),
    Registered(Project),
}
#[derive(PartialEq, Clone, Copy)]
enum Menu {
    Locations,
    Servers,
    Path,
}
pub struct Browser {
    pub open: bool,
    pub worker: Latest<Result<ResultData, String>>,
    data: Option<Listing>,
    name: TextEdit,
    query: TextEdit,
    path: TextEdit,
    guild: Option<String>,
    fresh: bool,
    menu: Option<Menu>,
    busy: bool,
    registering: bool,
    error: Option<String>,
}
impl Browser {
    pub fn new() -> Self {
        Self {
            open: false,
            worker: Latest::default(),
            data: None,
            name: TextEdit::new(""),
            query: TextEdit::new(""),
            path: TextEdit::new(""),
            guild: None,
            fresh: true,
            menu: None,
            busy: false,
            registering: false,
            error: None,
        }
    }
    fn valid_name(&self) -> bool {
        let name = self.name.text.trim();
        !name.is_empty()
            && !name.starts_with('.')
            && name != "node_modules"
            && name.len() <= 255
            && !name.contains(['/', '\\', ':'])
            && !name.chars().any(char::is_control)
    }
    fn duplicate(&self) -> bool {
        self.data.as_ref().is_some_and(|d| d.entries.iter().any(|e| e.name == self.name.text.trim()))
    }
    fn can_create(&self) -> bool {
        self.fresh
            && !self.busy
            && self.menu.is_none()
            && self.valid_name()
            && !self.duplicate()
            && self.data.as_ref().is_some_and(|d| d.guilds.len() < 2 || self.guild.is_some())
    }
}
fn browse(s: &mut State, directory: String) {
    let b = &mut s.project_browser;
    if b.busy || s.demo {
        return;
    }
    b.busy = true;
    b.error = None;
    b.menu = None;
    if b.data.as_ref().is_none_or(|d| d.directory != directory) {
        b.query.clear();
    }
    b.worker.request((s.port, directory), |(port, directory)| {
        let query = percent_encoding::percent_encode(directory.as_bytes(), percent_encoding::NON_ALPHANUMERIC);
        client::get(port, &format!("/api/projects/browse?directory={query}"))
            .and_then(|v| serde_json::from_value(v).map(ResultData::Browse).map_err(|e| e.to_string()))
    });
}
pub fn open(s: &mut State, tx: &mut Tx) {
    if s.project_browser.busy && s.project_browser.registering {
        return;
    }
    s.responsive.drawer = false;
    s.finder.clear();
    let b = &mut s.project_browser;
    b.open = true;
    b.fresh = true;
    b.menu = None;
    let directory = b.data.as_ref().map(|d| d.directory.clone()).unwrap_or_default();
    browse(s, directory);
    tx.focus("project-name", true);
}
fn close(s: &mut State, tx: &mut Tx) {
    if !s.project_browser.registering {
        s.project_browser.open = false;
        tx.focus("discover-projects", true);
    }
}
pub fn input_key(s: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    if event.key != rune::Key::Escape {
        return false;
    }
    let b = &mut s.project_browser;
    if b.menu.take().is_some() {
        tx.focus("project-location", true);
    } else if !b.fresh && !b.query.text.is_empty() {
        b.query.clear();
    } else {
        close(s, tx);
    }
    true
}
fn start(s: &mut State, project: Project, tx: &mut Tx) {
    if !s.project_browser.open || s.demo || !crate::identity::valid_id(&project.id) {
        return;
    }
    let id = project.id.clone();
    // Registration is authoritative even before the next inventory refresh.
    if !s.projects.iter().any(|p| p.id == id) {
        s.projects.push(project);
        s.finder.reindex(&s.projects);
    }
    s.project_browser.name.clear();
    s.project_browser.data = None;
    crate::project_create::open(s, &id, tx);
}
fn register(s: &mut State, directory: String, new_folder: Option<String>) {
    let b = &mut s.project_browser;
    if s.demo || b.busy || !b.open {
        return;
    }
    let Some(data) = &b.data else {
        return;
    };
    if data.guilds.len() > 1 && b.guild.is_none() {
        b.error = Some("Choose a Discord server first.".into());
        return;
    }
    let mut body = serde_json::json!({"directory":directory});
    if let Some(name) = new_folder {
        body["newFolder"] = name.into();
    }
    if let Some(guild) = &b.guild {
        body["guild"] = guild.clone().into();
    }
    b.busy = true;
    b.registering = true;
    b.error = None;
    b.menu = None;
    b.worker.request((s.port, body), |(port, body)| {
        client::post_timeout(port, "/api/projects/register", &body, std::time::Duration::from_secs(90))
            .and_then(|v| serde_json::from_value::<Project>(v).map_err(|e| e.to_string()))
            .and_then(|p| {
                if crate::identity::valid_id(&p.id) {
                    Ok(ResultData::Registered(p))
                } else {
                    Err("Invalid project ID. Refresh before retrying.".into())
                }
            })
    });
}
fn create(s: &mut State, _: &mut Tx) {
    let b = &s.project_browser;
    if b.can_create() {
        register(s, b.data.as_ref().unwrap().directory.clone(), Some(b.name.text.trim().into()));
    }
}
pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    let b = &mut s.project_browser;
    let Some(result) = b.worker.take() else {
        return false;
    };
    b.busy = false;
    b.registering = false;
    match result {
        Ok(ResultData::Browse(mut data)) => {
            data.entries.truncate(500);
            if !b.guild.as_ref().is_some_and(|g| data.guilds.contains(g)) {
                b.guild = (data.guilds.len() == 1).then(|| data.guilds[0].clone());
            }
            b.path = TextEdit::new(data.directory.clone());
            b.data = Some(data);
            tx.scroll_to_y("project-content", 0.0);
        }
        Ok(ResultData::Registered(project)) => {
            start(s, project, tx);
            crate::refresh(s);
        }
        Err(error) => {
            b.error = Some(error);
            b.data = None;
        }
    }
    true
}
fn tool(s: &State, key: &str, label: &str, icon: &str, action: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    dialogs::press(
        el().key(key)
            .role("button")
            .label(label)
            .help(label)
            .focusable(true)
            .size(36.0, 36.0)
            .center()
            .radius(8.0)
            .hover_fill(t.row)
            .focus_ring(2.0, 2.0, t.ink)
            .child(shell::icon(s, icon, 16.0, t.muted)),
        action,
    )
}
fn tab(s: &State, fresh: bool, label: &str) -> El {
    let t = s.preferences.theme();
    let selected = s.project_browser.fresh == fresh;
    let color = if selected { t.ink } else { t.muted };
    let mut tab = row()
        .key(if fresh { "project-new" } else { "project-existing" })
        .role("button")
        .label(label)
        .focusable(true)
        .checked(selected)
        .h(43.0)
        .gap(8.0)
        .center_y()
        .focus_ring(2.0, 2.0, t.ink)
        .child(shell::icon(s, if fresh { "FolderPlus" } else { "FolderOpen" }, 16.0, color))
        .child(text(label).font(TextStyle::new(14.0, 520.0).lh(18.6)).color(color));
    if selected {
        tab = tab.border_sides([0.0, 0.0, 2.0, 0.0], t.accent);
    }
    dialogs::press(tab.disabled(s.project_browser.registering), move |s, tx| {
        let b = &mut s.project_browser;
        b.fresh = fresh;
        b.menu = None;
        if b.data.is_none() && !b.busy {
            let path = b.path.text.clone();
            browse(s, path);
        }
        tx.focus(if fresh { "project-name" } else { "project-query" }, true);
    })
}
fn menu_trigger(s: &State, menu: Menu, label: &str) -> El {
    let b = &s.project_browser;
    let t = s.preferences.theme();
    let servers = menu == Menu::Servers;
    let key = if servers { "project-server" } else { "project-location" };
    let trigger = row()
        .key(key)
        .role("button")
        .label(label)
        .help_when_truncated(label)
        .focusable(true)
        .expanded(b.menu == Some(menu))
        .grow(1.0)
        .min_w(0.0)
        .h(42.0)
        .pl(14.0)
        .pr(17.0)
        .gap(10.0)
        .center_y()
        .radius(9.0)
        .fill(if b.fresh || servers { t.row } else { t.surface })
        .hover_fill(t.hover)
        .focus_ring(1.0, -1.0, t.ink)
        .child(shell::icon(s, if servers { "Hash" } else { "FolderOpen" }, 16.0, t.muted))
        .child(text(label).font(TextStyle::new(14.0, 450.0)).color(t.text).min_w(0.0).grow(1.0).truncate())
        .child(shell::icon(s, "ChevronDown", 16.0, t.muted));
    dialogs::press(trigger.disabled(b.busy), move |s, _| {
        let b = &mut s.project_browser;
        b.menu = if b.menu == Some(menu) { None } else { Some(menu) };
    })
}
fn menu(s: &State) -> El {
    let b = &s.project_browser;
    let t = s.preferences.theme();
    let Some(kind) = b.menu else {
        return el();
    };
    if kind == Menu::Path {
        return row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text_input(&b.path, dialogs::font(14.0))
                    .key("project-directory")
                    .label("Folder path")
                    .single_line()
                    .grow(1.0)
                    .min_w(0.0)
                    .h(42.0)
                    .px(14.0)
                    .fill(t.row)
                    .radius(9.0)
                    .color(t.text)
                    .focus_ring(1.0, -1.0, t.ink)
                    .on_edit(|s: &mut State| &mut s.project_browser.path)
                    .on_submit(|s: &mut State, _: &mut Tx| browse(s, s.project_browser.path.text.clone())),
            )
            .child(dialogs::action(s, "project-browse", "Go", false, false, |s, _| {
                browse(s, s.project_browser.path.text.clone())
            }));
    }
    let servers = kind == Menu::Servers;
    let mut list = col()
        .key("project-menu")
        .role("group")
        .w_full()
        .max_h(220.0)
        .scroll(ScrollSpec::default())
        .padding(5.0)
        .fill(t.surface)
        .radius(10.0)
        .border(1.0, t.rule);
    if let Some(data) = &b.data {
        for (i, value) in (if servers { &data.guilds } else { &data.locations }).iter().enumerate() {
            let selected = if servers { b.guild.as_ref() == Some(value) } else { data.directory == *value };
            let item = value.clone();
            list = list.child(dialogs::press(
                row()
                    .key(format!("project-option-{i}"))
                    .role("button")
                    .label(value)
                    .checked(selected)
                    .focusable(true)
                    .w_full()
                    .h(40.0)
                    .px(12.0)
                    .gap(10.0)
                    .center_y()
                    .radius(6.0)
                    .hover_fill(t.row)
                    .focus_ring(1.0, -1.0, t.ink)
                    .child(shell::icon(
                        s,
                        if selected {
                            "Check"
                        } else if servers {
                            "Hash"
                        } else {
                            "Folder"
                        },
                        16.0,
                        t.muted,
                    ))
                    .child(text(value).font(dialogs::font(14.0)).color(t.text).grow(1.0).min_w(0.0).truncate()),
                move |s, _| {
                    if servers {
                        s.project_browser.guild = Some(item.clone());
                        s.project_browser.menu = None;
                        s.project_browser.error = None;
                    } else {
                        browse(s, item.clone());
                    }
                },
            ));
        }
    }
    if !servers {
        list = list.child(dialogs::action(s, "project-path-edit", "Enter folder path…", false, false, |s, tx| {
            s.project_browser.menu = Some(Menu::Path);
            tx.focus("project-directory", true);
        }));
    }
    list
}
fn location(s: &State) -> El {
    menu_trigger(
        s,
        Menu::Locations,
        s.project_browser.data.as_ref().map_or("Choose location", |d| d.directory.as_str()),
    )
}
fn new_project(s: &State) -> El {
    let b = &s.project_browser;
    let t = s.preferences.theme();
    let mut form = col()
        .w_full()
        .gap(10.0)
        .child(text("Project name").font(TextStyle::new(13.0, 550.0)).color(t.text))
        .child(
            text_input(&b.name, TextStyle::new(14.0, 450.0))
                .key("project-name")
                .label("Project name")
                .placeholder("e.g. Storyboard", t.muted)
                .single_line()
                .w_full()
                .h(42.0)
                .px(14.0)
                .fill(t.row)
                .radius(9.0)
                .color(t.text)
                .focus_ring(1.0, -1.0, t.ink)
                .disabled(b.registering)
                .on_edit(|s: &mut State| &mut s.project_browser.name)
                .on_submit(create),
        )
        .child(text("Create in").font(TextStyle::new(13.0, 550.0)).color(t.text).mt(10.0))
        .child(row().w_full().child(location(s)));
    if matches!(b.menu, Some(Menu::Locations | Menu::Path)) {
        form = form.child(menu(s));
    }
    if let Some(data) = &b.data
        && !b.name.text.trim().is_empty()
    {
        let name = b.name.text.trim();
        let (hint, color) = if b.duplicate() {
            ("This folder already exists. Use Existing folder.".to_string(), t.danger)
        } else if !b.valid_name() {
            ("Enter a visible folder name without slashes or colons.".into(), t.danger)
        } else {
            let sep = if data.directory.contains('\\') { '\\' } else { '/' };
            (format!("{}{sep}{name}", data.directory.trim_end_matches(sep)), t.ink)
        };
        form = form.child(text(hint).key("project-destination").font(dialogs::font(13.0)).color(color).w_full().wrap());
    }
    form.child(dialogs::press(
        row()
            .key("project-register")
            .role("button")
            .label("Create project")
            .focusable(true)
            .disabled(!b.can_create())
            .opacity(if b.can_create() { 1.0 } else { 0.45 })
            .mt(10.0)
            .h(42.0)
            .px(18.0)
            .center_y()
            .gap(8.0)
            .radius(8.0)
            .fill(t.accent)
            .focus_ring(2.0, 2.0, t.ink)
            .child(shell::icon(s, "Plus", 16.0, crate::appearance::hex("#21151b")))
            .child(text("Create project").font(TextStyle::new(13.0, 620.0)).color(crate::appearance::hex("#21151b"))),
        create,
    ))
}
fn connect(s: &State, key: &str, path: &str, project: Option<&Project>, current: bool) -> El {
    let t = s.preferences.theme();
    let known = project.cloned();
    let directory = path.to_string();
    let label = match (current, known.is_some()) {
        (true, true) => "Open this project",
        (true, false) => "Connect this folder",
        (false, true) => "Open",
        _ => "Connect",
    };
    dialogs::press(
        el().key(key)
            .role("button")
            .label(label)
            .help(path)
            .focusable(true)
            .disabled(s.project_browser.busy)
            .h(36.0)
            .px(10.0)
            .radius(8.0)
            .hover_fill(t.hover)
            .focus_ring(1.0, 0.0, t.ink)
            .center()
            .child(text(label).font(TextStyle::new(13.0, 550.0)).color(t.ink)),
        move |s, tx| {
            if let Some(p) = known.clone() {
                start(s, p, tx);
            } else {
                register(s, directory.clone(), None);
            }
        },
    )
}
fn explorer(s: &State, narrow: bool) -> El {
    let b = &s.project_browser;
    let t = s.preferences.theme();
    let parent = b.data.as_ref().and_then(|d| d.parent.clone());
    let disabled = b.busy || parent.is_none();
    let path = row()
        .grow(1.0)
        .min_w(0.0)
        .center_y()
        .gap(3.0)
        .child(
            tool(s, "project-parent", "Parent folder", "ArrowUp", move |s, _| {
                if let Some(p) = &parent {
                    browse(s, p.clone())
                }
            })
            .disabled(disabled),
        )
        .child(location(s))
        .child(
            tool(s, "project-refresh", "Refresh folders", "RefreshCw", |s, _| {
                browse(s, s.project_browser.data.as_ref().map(|d| d.directory.clone()).unwrap_or_default())
            })
            .disabled(b.busy),
        );
    let search = text_input(&b.query, TextStyle::new(14.0, 450.0))
        .key("project-query")
        .label("Search folders")
        .placeholder("Search folders", t.muted)
        .single_line()
        .h(42.0)
        .pl(38.0)
        .pr(12.0)
        .radius(9.0)
        .fill(t.row)
        .color(t.text)
        .focus_ring(1.0, -1.0, t.ink)
        .child(shell::icon(s, "Search", 16.0, t.muted).absolute(13.0, 13.0))
        .on_edit(|s: &mut State| &mut s.project_browser.query);
    let mut body = col().w_full().gap(8.0);
    body = if narrow {
        body.child(path.w_full()).child(search.w_full())
    } else {
        body.child(row().w_full().gap(12.0).child(path).child(search.w(215.0)))
    };
    if matches!(b.menu, Some(Menu::Locations | Menu::Path)) {
        body = body.child(menu(s));
    }
    if b.busy && !b.registering {
        let mut rows = col().key("project-folders-loading").role("status").label("Loading folders").w_full();
        for w in [148.0, 110.0, 136.0, 120.0, 96.0] {
            rows = rows.child(
                row()
                    .w_full()
                    .h(50.0)
                    .gap(12.0)
                    .center_y()
                    .px(12.0)
                    .a11y_hidden()
                    .child(el().size(16.0, 16.0).fill(t.row).radius(4.0))
                    .child(el().w(w).h(12.0).fill(t.row).radius(4.0))
                    .child(el().grow(1.0))
                    .child(el().w(56.0).h(12.0).fill(t.row).radius(4.0)),
            );
        }
        return body.child(rows);
    }
    let Some(data) = &b.data else {
        return body;
    };
    let query = b.query.text.trim().to_lowercase();
    let indices: Vec<_> = data
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.name.to_lowercase().contains(&query))
        .map(|(i, _)| i)
        .collect();
    if indices.is_empty() {
        body = body
            .child(
                text(if query.is_empty() { "No subfolders here." } else { "No matching folders." })
                    .font(dialogs::font(14.0))
                    .color(t.muted)
                    .py(12.0),
            )
            .child(dialogs::action(s, "project-here", "Create a project here", false, false, |s, tx| {
                let b = &mut s.project_browser;
                b.fresh = true;
                b.name = TextEdit::new(b.query.text.clone());
                tx.focus("project-name", true);
            }));
    } else {
        body =
            body.child(col().key("project-folder-scroll").w_full().growth(rune::GrowthSpec::default()).virtual_rows(
                indices.len(),
                50.0,
                |_: &State, i| format!("project-row-{i}").into(),
                move |s: &State, i| {
                    let t = s.preferences.theme();
                    let entry = &s.project_browser.data.as_ref().unwrap().entries[indices[i]];
                    let directory = entry.directory.clone();
                    row()
                        .key(format!("project-row-{i}"))
                        .w_full()
                        .h(50.0)
                        .center_y()
                        .px(8.0)
                        .radius(9.0)
                        .hover_fill(t.row)
                        .child(dialogs::press(
                            row()
                                .key(format!("project-folder-{i}"))
                                .role("button")
                                .label(format!("Browse {}", entry.name))
                                .focusable(true)
                                .disabled(s.project_browser.busy)
                                .grow(1.0)
                                .min_w(0.0)
                                .h(50.0)
                                .gap(10.0)
                                .center_y()
                                .focus_ring(1.0, -1.0, t.ink)
                                .child(shell::icon(s, "Folder", 17.0, t.muted))
                                .child(text(&entry.name).font(dialogs::font(14.0)).color(t.text).min_w(0.0).truncate())
                                .child(shell::icon(s, "ChevronRight", 14.0, t.muted)),
                            move |s, _| browse(s, directory.clone()),
                        ))
                        .child(connect(
                            s,
                            &format!("project-connect-{i}"),
                            &entry.directory,
                            entry.registered.as_ref(),
                            false,
                        ))
                },
            ));
    }
    if data.parent.is_some() {
        body = body.child(connect(s, "project-connect-current", &data.directory, data.registered.as_ref(), true));
    }
    body
}
pub fn view(s: &State, viewport: (f32, f32)) -> El {
    let b = &s.project_browser;
    let t = s.preferences.theme();
    let width = viewport.0
        - if s.detached || s.preferences.sidebar_hidden || viewport.0 < crate::responsive::DRAWER_BELOW {
            88.0
        } else {
            100.0 + crate::sidebar_resize::width(s.preferences.sidebar_width, viewport.0)
        };
    let title = (width * 0.05).clamp(29.0, 36.0);
    let mut content = col()
        .w_full()
        .max_w(570.0)
        .min_w(0.0)
        .gap(10.0)
        .child(shell::icon(s, "Brand", 49.0, t.ink).mb(8.0))
        .child(text("# PROJECTS").font(TextStyle::new(13.0, 630.0).tracking(1.56)).color(t.ink))
        .child(
            text("Add a project")
                .role("heading")
                .font(TextStyle::new(title, 610.0).lh(title * 1.2).tracking(-title * 0.04))
                .color(t.text),
        )
        .child(
            text(if b.fresh {
                "Give your project a folder and a Discord channel for its threads."
            } else {
                "Browse folders by name. Connect a folder or open an existing project."
            })
            .font(dialogs::font(14.0))
            .color(t.muted)
            .w_full()
            .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(16.0)
                .my(10.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], t.rule)
                .child(tab(s, true, "New project"))
                .child(tab(s, false, "Existing folder")),
        );
    if b.data.as_ref().is_some_and(|d| d.guilds.len() > 1) {
        content = content.child(row().w_full().child(menu_trigger(
            s,
            Menu::Servers,
            b.guild.as_deref().unwrap_or("Choose a Discord server…"),
        )));
        if b.menu == Some(Menu::Servers) {
            content = content.child(menu(s));
        }
    }
    if let Some(error) = &b.error {
        content = content
            .child(
                text(error)
                    .key("project-browser-error")
                    .role("alert")
                    .font(dialogs::font(13.0))
                    .color(t.danger)
                    .w_full()
                    .wrap(),
            )
            .child(dialogs::action(s, "project-reload", "Reload folders", false, false, |s, _| {
                browse(s, String::new())
            }));
    }
    if b.registering || b.busy && b.fresh {
        content = content.child(
            text(if b.registering { "Adding project…" } else { "Loading folders…" })
                .role("status")
                .font(dialogs::font(13.0))
                .color(t.muted),
        );
    }
    content = content.child(if b.fresh { new_project(s) } else { explorer(s, width < 560.0) });
    col()
        .key("project-browser")
        .role("region")
        .label("Add a project")
        .w_full()
        .h_full()
        .radius(14.0)
        .clip_rounded(14.0)
        .fill(t.surface)
        .border(1.0, t.rule)
        .child(
            row()
                .w_full()
                .px(24.0)
                .py(18.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], t.rule)
                .child(text("Projects").font(TextStyle::new(14.0, 650.0)).color(t.text).grow(1.0))
                .child(tool(s, "project-browser-close", "Close project browser", "X", close).disabled(b.registering)),
        )
        .child(
            col()
                .key("project-content")
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .items_center()
                .scroll(ScrollSpec::default())
                .px(18.0)
                .py((viewport.1 * 0.06).clamp(28.0, 88.0))
                .child(content),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_pane_browses_without_submitting_a_prompt() {
        let mut s = crate::initial();
        s.demo = true;
        s.preferences.sidebar_hidden = false;
        s.project_browser.open = true;
        s.project_browser.data=Some(serde_json::from_value(serde_json::json!({"directory":"/work","parent":"/","locations":["/work"],"guilds":[],"entries":[{"name":"repo","directory":"/work/repo"}]})).unwrap());
        for bad in ["../out", ".hidden", "a/b", "repo", ""] {
            s.project_browser.name = TextEdit::new(bad);
            assert!(!s.project_browser.can_create());
        }
        s.project_browser.name = TextEdit::new("Storyboard");
        assert!(s.project_browser.can_create());
        let mut rt = rune::Runtime::new(s, crate::ui::view, (1440.0, 940.0), rune::Env::new(true, 1.0));
        rt.set_system_reduced_motion(true);
        for _ in 0..3 {
            rt.frame(0.016);
        }
        assert!(rt.find("project-register").is_some());
        assert!(rt.find("discover-projects").is_some());
        let (x, y) = rt.find("project-existing").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        assert!(rt.find("project-folder-0").is_some());
        assert!(rt.find("project-connect-0").is_some());
        assert!(rt.state.composer.outgoing.is_empty());
    }
}
