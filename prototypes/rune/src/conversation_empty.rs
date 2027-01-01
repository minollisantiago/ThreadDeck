//! Native port of main's conversation-empty.tsx/CSS. Suggestions only
//! edit the current project draft; session/thread creation remains receipt-driven.
use crate::{State,loading_loom,shell};
use rune::{El,Icon,TextStyle,Tx,col,el,text};

const PROMPTS:[&str;3]=["Explain the architecture","Review uncommitted changes","Find missing tests"];
const PROMPT_WIDTH: f32 = 320.0;
pub struct Empty {pub loom:loading_loom::Motion,pub artwork:crate::ui::recovery::Artwork,width:f32,height:f32}
impl Default for Empty{fn default()->Self{Self{loom:Default::default(),artwork:Default::default(),width:800.0,height:320.0}}}
pub fn visible(s:&State)->bool{
    match &s.project_draft {
        Some(key) => !s.composer.outgoing.iter().any(|item| &item.thread == key),
        None => !s.detached && !s.replay_mode && !s.demo && s.thread.is_none(),
    }
}
fn has_draft(s:&State)->bool{s.project_draft.as_ref().and_then(|key|s.composer.drafts.get(key)).is_some_and(|draft|!draft.text.text.is_empty())}
fn blocked(s:&State)->bool{
    s.project_draft.as_ref().is_none_or(|key|s.composer.blocked(key)||s.draft_store.problem(key).is_some())||s.composer_stale()
}
fn choose(s:&mut State,index:usize,tx:&mut Tx){
    if !visible(s)||blocked(s)||has_draft(s){return;}
    let(Some(key),Some(prompt))=(s.project_draft.clone(),PROMPTS.get(index))else{return;};
    let draft=s.composer.drafts.entry(key.clone()).or_default();
    draft.text.insert(prompt);draft.text.set_caret(prompt.len());
    tx.focus(format!("composer-{key}"),true);tx.request_poll();
}
fn workspace_actions(s: &State, width: f32) -> El {
    let t = s.preferences.theme();
    let mut copy = col().w(width).min_w(0.0).gap(10.0);
    if s.startup_navigation.missing() {
        copy = copy.child(text("Your last thread is unavailable.").role("status")
            .font(TextStyle::new(12.0, 400.0).lh(22.8)).color(t.muted).w_full().wrap().mb(15.0));
    }
    let actions: [(&str, &str, &str, fn(&mut State, &mut Tx)); 3] = [
        ("workspace-find", "Find a conversation", "Ctrl K", crate::finder::activate),
        ("workspace-new", "New conversation", "Ctrl N", crate::project_create::choose),
        ("workspace-connect", "Connect a project", "Ctrl J", crate::project_browser::open),
    ];
    for (key, label, shortcut, action) in actions {
        let button = rune::row().key(key).role("button").label(label).help(shortcut).focusable(true)
            .w_full().min_h(36.0).px(12.0).py(8.0).center_y().gap(8.0).radius(6.0)
            .border(1.0, t.rule).hover_fill(t.hover).focus_ring(2.0, 4.0, t.accent)
            .child(text(label).font(TextStyle::new(11.0, 400.0).lh(17.6)).color(t.muted).grow(1.0).min_w(0.0).wrap())
            .child(text(shortcut).font(TextStyle::new(9.0, 400.0)).color(t.subtle).a11y_hidden());
        copy = copy.child(crate::dialogs::press(button, action));
    }
    copy
}

fn project_prompts(s:&State,width:f32)->El{
    let t=s.preferences.theme();
    let name=s.project_draft.as_deref().and_then(|key|key.strip_prefix("project:")).and_then(|id|s.projects.iter().find(|p|p.id==id)).map_or("this project",|p|p.name.as_str());
    let draft=has_draft(s);let disabled=draft||blocked(s);
    let mut prompts = col().key("conversation-suggestions").role("group").label("Suggested prompts").w_full();
    let icons = ["Layers", "GitCompareArrows", "FlaskConical"];
    for (index, prompt) in PROMPTS.iter().enumerate() {
        let mut button = rune::row().key(format!("conversation-suggestion-{index}"))
            .role("button").label(*prompt).focusable(true).disabled(disabled)
            .w_full().center_y().gap(13.0).py(16.0).hover_fill(t.hover)
            .focus_ring(2.0, 4.0, t.accent).opacity(if disabled { 0.5 } else { 1.0 })
            .child(shell::icon(s, icons[index], 19.0, t.ink))
            .child(text(*prompt).font(TextStyle::new(16.0, 500.0).lh(23.2).tracking(-0.24))
                .color(t.text).grow(1.0).min_w(0.0).wrap())
            .child(shell::icon(s, "ArrowUpRight", 17.0, t.subtle));
        if index > 0 { button = button.border_sides([1.0, 0.0, 0.0, 0.0], t.rule); }
        prompts = prompts.child(crate::dialogs::press(button, move |s, tx| choose(s, index, tx)));
    }
    let title = (width * 0.05).clamp(29.0, 36.0);
    let mut copy = col().key("conversation-empty-copy").w(width.min(PROMPT_WIDTH)).min_w(0.0)
        .child(shell::icon(s, "Brand", 49.0, t.ink).mb(23.0))
        .child(text(name.to_uppercase()).key("conversation-empty-project").w_full().truncate().help_when_truncated(name)
            .font(TextStyle::new(13.0, 630.0).lh(19.0).tracking(1.56)).color(t.ink).mb(10.0))
        .child(text("Start a thread").key("conversation-empty-title").role("heading").w_full().wrap()
            .font(TextStyle::new(title, 610.0).lh(title * 1.2).tracking(-title * 0.04)).color(t.text).mb(20.0))
        .child(prompts);
    // Reserve the hint line so choosing a prompt doesn't shift the list.
    copy = copy.child(if draft {
        text("Clear your draft to use a suggestion.").key("conversation-empty-draft-hint")
            .font(TextStyle::new(13.0, 400.0).lh(19.5)).color(t.muted).mt(12.0).w_full().wrap()
    } else { el().h(31.5) });
    if s.composer_stale(){copy=copy.child(crate::session_controls::button(s,"reconnect-project-create","Refresh project connection",|s,_|{crate::refresh(s);crate::session_controls::refresh(s);} ).mt(12.0));}
    copy
}
pub fn view(s:&State,reduced:bool)->El{
    if !visible(s){return el();}
    let t=s.preferences.theme();let width=s.conversation_empty.width;let narrow=width<=550.0;
    let mask=if narrow{(0.65,0.78)}else{(0.48,0.60)};
    let missing = s.project_draft.is_none() && s.startup_navigation.missing();
    let (key,label,copy) = if s.project_draft.is_some() {
        ("project-create-welcome", "New conversation", project_prompts(s,width))
    } else {
        ("workspace-empty", "Conversation actions", workspace_actions(s,if narrow && missing {width} else {width*mask.0}))
    };
    let mut view=col().key(key).role("region").label(label).w_full().min_h(if narrow{290.0}else{320.0}).py(32.0).justify_center()
        .on_layout_tx(|s:&mut State,[_,_,w,h],tx|{if (s.conversation_empty.width-w).abs()>0.1||(s.conversation_empty.height-h).abs()>0.1{s.conversation_empty.width=w;s.conversation_empty.height=h;tx.request_poll();}});
    if missing {
        use crate::ui::recovery::{illustration, Scene};
        let art = illustration(s, Scene::LostThread, if narrow {160.0} else {320.0});
        if narrow { return view.items_center().gap(16.0).child(art).child(copy); }
        return view.child(rune::row().w_full().center_y().child(copy).child(el().grow(1.0).min_w(0.0).center().child(art)));
    }
    let mask = if s.project_draft.is_some() {
        if width <= 420.0 { return view.py(12.0).items_center().child(copy); }
        let start = PROMPT_WIDTH / width;
        (start, start + 0.16)
    } else { mask };
    view=view.child(loading_loom::calendar_background(s,&s.conversation_empty.loom,reduced,"conversation-empty-loom",mask)).child(copy);
    if !reduced{
        let paused=s.conversation_empty.loom.paused();let label=if paused{"Resume loom animation"}else{"Pause loom animation"};
        const PAUSE:Icon=Icon{name:"conversation-loom-pause",view:24.0,body:r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="14" y="3" width="5" height="18" rx="1"/><rect x="5" y="3" width="5" height="18" rx="1"/></g>"#};
        const PLAY:Icon=Icon{name:"conversation-loom-play",view:24.0,body:r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="m6 3 14 9-14 9Z"/>"#};
        view=view.child(crate::dialogs::press(el().key("conversation-empty-pause").role("button").label(label).help(label).focusable(true).checked(paused)
            .size(28.0,28.0).radius(5.0).center().hover_fill(t.hover).focus_ring(2.0,4.0,t.accent)
            .absolute((width-if narrow{28.0}else{46.0}).max(0.0),(s.conversation_empty.height-if narrow{28.0}else{43.0}).max(0.0))
            .child(rune::icon(if paused{&PLAY}else{&PAUSE},12.0).color(t.subtle).a11y_hidden()),|s,tx|s.conversation_empty.loom.toggle(tx.t())));
    }view
}

#[cfg(test)]mod tests{
    use super::*;
    const PROJECT:&str="100000000000000010";const KEY:&str="project:100000000000000010";
    fn runtime(width:f32,reduced:bool)->rune::Runtime<State>{
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;s.thread=None;s.project_draft=Some(KEY.into());s.messages.clear();s.cursor.clear();
        s.projects=vec![crate::client::Project{id:PROJECT.into(),name:"My project".into(),sessions:vec![]}];
        s.chat_header=crate::chat_header::Header::default();
        let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()as u64;
        s.chat_header.accept_snapshot(&crate::client::Snapshot{checked_at:None,attention_available:true,projects:vec![],health:Some("connected".into()),last_success_at:Some(now)},0.0);
        s.composer=crate::composer::Composer::new(true);s.draft_store=crate::draft_store::Store::new(true);
        s.composer.drafts.insert(KEY.into(),Default::default());
        let mut rt=rune::Runtime::new(s,|s,cx|view(s,cx.is_reduced_motion()),(width,420.0),rune::Env::new(true,1.0));rt.set_system_reduced_motion(reduced);for _ in 0..3{rt.frame(0.016);}rt
    }
    #[test]fn task_labels_and_project_heading_match_the_electron_reference(){
        let rt=runtime(800.0,false);
        assert!(rt.find("conversation-empty-project").is_some());
        assert!(rt.find("conversation-empty-title").is_some());
        for i in 0..3{assert!(rt.find(&format!("conversation-suggestion-{i}")).is_some());}
        assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn no_selection_offers_workspace_actions_until_a_project_is_chosen(){
        let mut rt=runtime(800.0,true);
        rt.state.demo=false;
        rt.state.project_draft=None;
        rt.update(|_,tx|tx.focus("workspace-new",true));
        rt.frame(0.016);
        for key in ["workspace-find","workspace-new","workspace-connect","conversation-empty-loom"] {
            assert!(rt.find(key).is_some(),"missing {key}");
        }
        assert!(rt.find("conversation-suggestions").is_none());
        rt.key(rune::Key::Enter.into());rt.key_up(rune::Key::Enter.into());rt.frame(0.016);
        assert!(rt.state.choosing_project);
        assert!(rt.state.project_draft.is_none());
        rt.update(|s,tx|crate::project_create::open(s,PROJECT,tx));rt.frame(0.016);
        assert!(rt.find("workspace-new").is_none());
        assert!(rt.find("conversation-suggestions").is_some());
    }
    #[test]fn suggestion_never_overwrites_a_draft_or_bypasses_delivery_guards(){
        let mut rt=runtime(800.0,false);rt.state.composer.drafts.get_mut(KEY).unwrap().text.insert("Keep this draft");
        choose(&mut rt.state,0,&mut Tx::default());assert_eq!(rt.state.composer.drafts[KEY].text.text,"Keep this draft");
        rt.state.composer.drafts.get_mut(KEY).unwrap().text.replace_text("");rt.state.composer.uploading=true;
        choose(&mut rt.state,1,&mut Tx::default());assert!(rt.state.composer.drafts[KEY].text.text.is_empty());assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn suggestions_fill_only_text_and_keep_attachment_intent_and_caret(){
        let mut rt=runtime(800.0,false);
        let file:crate::composer::File=serde_json::from_value(serde_json::json!({"id":"fixture-upload","name":"note.txt","available":false,"size":17})).unwrap();
        rt.state.composer.drafts.get_mut(KEY).unwrap().files.push(file.clone());
        choose(&mut rt.state,2,&mut Tx::default());
        let draft=&rt.state.composer.drafts[KEY];assert_eq!(draft.text.text,PROMPTS[2]);assert_eq!(draft.text.anchor,PROMPTS[2].len());assert_eq!(draft.text.focus,PROMPTS[2].len());
        assert!(draft.files==vec![file]);assert!(rt.state.composer.outgoing.is_empty());
        choose(&mut rt.state,0,&mut Tx::default());assert_eq!(rt.state.composer.drafts[KEY].text.text,PROMPTS[2]);
    }
    #[test]fn offline_or_whitespace_drafts_cannot_be_overwritten(){
        let mut rt=runtime(800.0,false);rt.state.composer.drafts.get_mut(KEY).unwrap().text.insert(" ");
        choose(&mut rt.state,0,&mut Tx::default());assert_eq!(rt.state.composer.drafts[KEY].text.text," ");
        rt.state.composer.drafts.get_mut(KEY).unwrap().text.replace_text("");rt.state.chat_header.invalidate();
        choose(&mut rt.state,1,&mut Tx::default());assert!(rt.state.composer.drafts[KEY].text.text.is_empty());
    }
    #[test]fn suggestions_and_motion_control_are_keyboard_operable(){
        let mut rt=runtime(800.0,false);rt.update(|_,tx|tx.focus("conversation-suggestion-0",true));rt.frame(0.016);
        rt.key(rune::Key::Enter.into());rt.key_up(rune::Key::Enter.into());rt.frame(0.016);
        assert_eq!(rt.state.composer.drafts[KEY].text.text,PROMPTS[0]);assert!(rt.state.composer.outgoing.is_empty());
        rt.update(|_,tx|tx.focus("conversation-empty-pause",true));rt.frame(0.016);
        rt.key(rune::Key::Enter.into());rt.key_up(rune::Key::Enter.into());rt.frame(0.016);assert!(rt.state.conversation_empty.loom.paused());
    }
    #[test]fn narrow_layout_and_reduced_motion_keep_all_controls_in_bounds(){
        let rt=runtime(420.0,true);assert!(rt.find("conversation-empty-pause").is_none());
        let rect=rt.presented("conversation-empty-copy").unwrap().0;assert!((rect[2]-320.0).abs()<1.0);
    }
    #[test]fn reduced_motion_and_pause_stop_the_loom_clock(){
        let mut rt=runtime(800.0,true);for _ in 0..60{rt.frame(0.016);}assert!(!rt.animating());
        let mut rt=runtime(800.0,false);rt.update(|s,tx|s.conversation_empty.loom.toggle(tx.t()));for _ in 0..60{rt.frame(0.016);}assert!(!rt.animating());
        assert!(!rt.state.plugins.calendar_view.loom.paused(),"The empty state must not pause Calendar");
    }
}
