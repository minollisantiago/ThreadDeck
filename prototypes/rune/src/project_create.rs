//! A project draft is not a Discord thread. Only a submitted receipt supplies
//! the real thread/session identity. Merely opening this editor is read-only.
use crate::{State, client::Session};
use rune::{El, Tx, col, el, row, text, text_input, TextEdit, TextStyle, ScrollSpec};
pub struct Picker {pub query:TextEdit,pub selected:usize}
impl Default for Picker {fn default()->Self{Self{query:TextEdit::new(""),selected:0}}}
fn projects(s:&State)->Vec<usize>{
    let query=s.project_picker.query.text.trim().to_lowercase();
    s.projects.iter().enumerate().filter(|(_,p)|crate::identity::valid_id(&p.id)&&p.name.to_lowercase().contains(&query)).map(|(i,_)|i).collect()
}
fn picker_key(s:&mut State,event:&rune::KeyEvent,tx:&mut Tx)->bool{
    if event.mods.cmd||event.mods.alt||tx.focused()!=Some("project-create-search"){return false;}
    let hits=projects(s);
    match event.key{
        rune::Key::Down=>s.project_picker.selected=(s.project_picker.selected+1).min(hits.len().saturating_sub(1)),
        rune::Key::Up=>s.project_picker.selected=s.project_picker.selected.saturating_sub(1),
        rune::Key::Enter=>{if let Some(i)=hits.get(s.project_picker.selected){let id=s.projects[*i].id.clone();open(s,&id,tx);}return true;},
        _=>return false,
    }
    if let Some(i)=hits.get(s.project_picker.selected){tx.scroll_into_view(format!("create-in-{}",s.projects[*i].id));}true
}

pub fn open(s: &mut State, id: &str, tx: &mut Tx) {
    if s.demo || !crate::identity::valid_id(id) { return; }
    let Some(index) = s.projects.iter().position(|p| p.id == id) else { return; };
    s.choosing_project = false;
    s.schedules.visible = false;
    s.proposals.visible = false;
    s.plugins.visible = false;
    crate::route_history::checkpoint(s); crate::reading::leave(s, tx);
    let key = format!("project:{id}");
    if !s.composer.drafts.contains_key(&key) { let draft = s.draft_store.load(&key); s.composer.drafts.insert(key.clone(), draft); }
    s.project = index; s.thread = None; s.project_draft = Some(key.clone());
    s.generation += 1; s.busy = false; s.messages.clear(); s.cursor.clear();
    s.before = None; s.loading_older = false; s.older_error = None; s.history_error = None;
    s.navigation = Default::default(); s.unread = crate::unread::Unread::default();
    s.replay_mode = false; s.replay.running = false; s.away = false;
    s.composer.expanded = false; s.composer.editor_anchor = None; s.composer.editor_prefix = None;
    s.commands.open = false; s.models.open = false; s.preview.close(); s.finder.clear();
    s.catch_up.visible = false; s.catch_up.tab_open = false;
    s.title = "New conversation".into();
    if s.detached { tx.set_title("New conversation · ThreadDeck Rust"); }
    tx.focus(format!("composer-{key}"), true);
}
pub fn choose(s: &mut State, tx: &mut Tx) { if !s.demo { s.choosing_project = true;s.project_picker=Picker::default();tx.focus("project-create-search", true); } }
pub fn modal(s: &State,viewport:(f32,f32)) -> El {
    if !s.choosing_project { return el(); } let t = s.preferences.theme();
    let hits=projects(s);let mut list = col().key("project-create-results").role("listbox").label("Registered projects").w_full().px(12.0).py(8.0);
    for (index,i) in hits.iter().enumerate() {
        let project=&s.projects[*i];
        let id = project.id.clone();
        let active=index==s.project_picker.selected;
        list=list.child(col().key(format!("create-in-{id}")).role("option").label(format!("New conversation in {}",project.name)).a11y_selected(active).w_full().padding(14.0).gap(7.0).radius(7.0)
            .fill(if active{t.row}else{t.surface}).hover_fill(t.row).focusable(true).focus_ring(2.0,2.0,t.ink)
            .child(text(&project.name).font(TextStyle::new(13.0,500.0).lh(20.15)).color(t.text))
            .child(text("Create an OpenCode session and Discord thread").font(crate::dialogs::font(11.0)).color(t.subtle).w_full().wrap())
            .on_hover_change(move|s:&mut State,inside,_|{if inside{s.project_picker.selected=index;}})
            .on_press(move|s:&mut State,tx:&mut Tx|open(s,&id,tx)));
    }
    if hits.is_empty(){list=list.child(text("No matching projects.").key("project-create-empty").font(crate::dialogs::font(12.0)).color(t.subtle).padding(14.0));}
    crate::dialogs::top("project-create-dialog","New conversation · choose a registered project","new-conversation",viewport,|s,_|s.choosing_project=false)
        .child(crate::dialogs::frame(s,"project-create-panel",650.0).max_h(viewport.1*0.8).on_key_preview(picker_key)
            .child(row().w_full().padding(20.0).gap(12.0).center_y().border_sides([0.0,0.0,1.0,0.0],t.rule)
                .child(crate::dialogs::glyph("Search",18.0,t.subtle))
                .child(text_input(&s.project_picker.query,crate::dialogs::font(14.0)).key("project-create-search").label("Find a project").placeholder("Find a project…",t.subtle).single_line().grow(1.0).min_w(0.0).h(22.0).color(t.text)
                    .role("combobox").expanded(!hits.is_empty()).controls("project-create-results").active_descendant(hits.get(s.project_picker.selected.min(hits.len().saturating_sub(1))).map_or(String::new(),|i|format!("create-in-{}",s.projects[*i].id)))
                    .on_edit(|s:&mut State|&mut s.project_picker.query).on_input_change(|s:&mut State,_:&mut Tx|s.project_picker.selected=0))
                .child(crate::dialogs::close_button(s,"cancel-project-create","Close new session picker",|s,_|s.choosing_project=false)))
            .child(list.max_h((viewport.1*0.8-114.0).min(viewport.1*0.55).max(0.0)).min_h(0.0).scroll(ScrollSpec::default()))
            .child(crate::dialogs::hints(s,true)))
}
pub fn current(s: &mut State, tx: &mut Tx) {
    let id = s.project_draft.as_deref().and_then(|key| key.strip_prefix("project:")).map(str::to_owned)
        .or_else(|| s.projects.iter().find(|p| p.sessions.iter().any(|session| session.thread_id == s.thread && s.thread.is_some())).map(|p| p.id.clone()))
        .or_else(|| s.projects.get(s.project).map(|p| p.id.clone()));
    if let Some(id) = id { open(s, &id, tx); }
}
pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    if s.plugins.visible || s.proposals.visible || s.schedules.visible || s.choosing_project || s.project_browser.open || s.rename.open || s.preview.open || s.shell.popup.is_some() || s.replay_mode { return false; }
    let Some(key) = s.project_draft.as_ref() else { return false; };
    let Some(item) = s.composer.outgoing.iter().find(|o| &o.thread == key && o.state == "submitted").cloned() else { return false; };
    let (Some(thread), Some(session)) = (item.created_thread.clone(), item.created_session.clone()) else { return false; };
    let Some(index) = key.strip_prefix("project:").and_then(|id| s.projects.iter().position(|p| p.id == id)) else { return false; };
    let selected = Session { id: session, thread_id: Some(thread.clone()), title: item.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect(), guild_id: s.projects[index].sessions.iter().find_map(|session| session.guild_id.clone()), status: "working".into(), updated_at: 0, response_at: None, agent_count: 1 };
    // Receipt metadata is authoritative; inventory may not include creation yet.
    s.project = index; crate::open_thread(s, selected, tx); crate::refresh(s);
    s.composer.acknowledge_creation(&item.id);
    tx.focus(format!("composer-{thread}"), true); true
}
pub fn welcome(s: &State) -> El {
    let t = s.preferences.theme();
    let name = s.project_draft.as_deref().and_then(|key| key.strip_prefix("project:")).and_then(|id| s.projects.iter().find(|p| p.id == id)).map_or("this project", |p| p.name.as_str());
    let mut view = col().key("project-create-welcome").w_full().min_h(220.0).center().gap(12.0)
        .child(text("Start a conversation").font(TextStyle::new(16.0, 500.0)).color(t.text))
        .child(text(format!("Your first Send or Queue creates a linked Kimaki session and Discord thread in {name}. Opening a draft sends nothing.")).font(TextStyle::new(12.0, 400.0)).color(t.subtle).w_full().wrap());
    if s.composer_stale() { view = view.child(crate::session_controls::button(s, "reconnect-project-create", "Refresh project connection", |s, _| { crate::refresh(s); crate::session_controls::refresh(s); })); }
    view
}

#[cfg(test)]mod tests{
    use super::*;
    fn runtime(size:(f32,f32))->rune::Runtime<State>{
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;s.choosing_project=true;s.projects=vec![crate::client::Project{id:"100000000000000010".into(),name:"Fixture".into(),sessions:vec![]}];
        let mut rt=rune::Runtime::new(s,crate::ui::view,size,rune::Env::new(true,1.0));rt.frame(0.0);rt.update(|_,tx|tx.focus("project-create-search",true));rt.frame(0.0);rt
    }
    #[test]fn new_session_matches_top_margin_width_and_read_only_project_rows(){
        let rt=runtime((1440.0,940.0));let rect=rt.presented("project-create-panel").unwrap().0;
        assert_eq!(rect[0],395.0);assert!((rect[1]-75.2).abs()<0.1);assert_eq!(rect[2],650.0);assert!((rect[3]-201.9).abs()<5.0,"{rect:?}");
        assert!(rt.find("create-in-100000000000000010").is_some());assert!(rt.state.project_draft.is_none());assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn picker_filters_locally_and_escape_closes_without_creating(){
        let mut rt=runtime((1440.0,940.0));rt.key(rune::Key::Text("missing".into()).into());rt.frame(0.0);assert!(rt.find("project-create-empty").is_some());
        rt.key(rune::Key::Escape.into());rt.frame(0.0);assert!(!rt.state.choosing_project);assert!(rt.state.project_draft.is_none());assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn enter_on_close_does_not_create_a_project_draft(){
        let mut rt=runtime((1440.0,940.0));rt.update(|_,tx|tx.focus("cancel-project-create",true));rt.frame(0.0);rt.key(rune::Key::Enter.into());rt.key_up(rune::Key::Enter.into());rt.frame(0.0);
        assert!(!rt.state.choosing_project);assert!(rt.state.project_draft.is_none());
    }
}
