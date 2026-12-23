use crate::{State, client, session_controls as controls};
use rune::{Align, Anim, Curve, Easing, El, Latest, ScrollSpec, Side, TextEdit, TextStyle, Transition, Tx, col, el, row, text, text_input};
use serde::Deserialize;

#[derive(Clone, Deserialize)]
pub struct Model { #[serde(rename="providerID")] pub provider: String, pub id: String, pub name: String, #[serde(default)] pub variants: Vec<String> }
impl Model { fn key(&self) -> String { format!("{}/{}", self.provider, self.id) } }
#[derive(Clone, PartialEq, Deserialize, serde::Serialize)]
pub struct Current { #[serde(rename="providerID")] pub provider: String, pub id: String, #[serde(skip_serializing_if="Option::is_none")] pub variant: Option<String> }
#[derive(Clone, Default, PartialEq, Deserialize, serde::Serialize)]
pub enum Starting { #[default] Inherit, Automatic, Model(Current) }
impl Starting {
    fn resolve<'a>(&'a self, default: Option<&'a Current>) -> Option<&'a Current> {
        match self { Self::Inherit => default, Self::Automatic => None, Self::Model(model) => Some(model) }
    }
    pub fn submit(&self, body: &mut serde_json::Value) {
        if !matches!(self, Self::Inherit) { body["initialModel"] = serde_json::json!(self.resolve(None)); }
    }
}
const AUTOMATIC: &str = "Automatic";
#[derive(Deserialize)] pub struct Catalog { pub current: Option<Current>, pub models: Vec<Model> }
pub struct Picker {
    pub worker: Latest<(u64, Result<Catalog, String>)>, pub open: bool, variants_only: bool,
    catalog: Option<Catalog>, thread: Option<String>, loading: bool, error: Option<String>,
    query: TextEdit, selected: String, variant: String, pending: Option<String>, requested: Option<String>, consume: Option<String>,
    cursor: usize, observed_query: String,
    saving: bool, pub save_worker: Latest<(u64, Option<Current>, Result<serde_json::Value, String>)>,
}
impl Picker { pub fn new() -> Self { Self { worker: Latest::default(), open: false, variants_only: false, catalog: None, thread: None, loading: false, error: None, query: TextEdit::new(""), selected: String::new(), variant: "default".into(), pending: None, requested: None, consume: None, cursor:0, observed_query:String::new(), saving:false, save_worker:Latest::default() } } }
pub fn supported(s: &State) -> bool {
    if s.project_draft.is_some() { s.controls.supports("initial-model") }
    else { s.thread.is_some() && s.controls.supports("model-controls") }
}
fn starting<'a>(s: &'a State, default: Option<&'a Current>) -> Option<&'a Current> {
    match s.project_draft.as_ref().and_then(|key| s.composer.drafts.get(key)) {
        Some(draft) => draft.starting.resolve(default), None => default,
    }
}
fn refresh(s: &mut State) {
    let Some(key) = s.draft_key().cloned() else { return; };
    if !supported(s) || s.models.loading { return; }
    let path = if let Some(project) = key.strip_prefix("project:") { format!("/api/chat/projects/{project}/models") } else { format!("/api/chat/threads/{key}/models") };
    s.models.thread = Some(key); s.models.loading = true; s.models.error = None;
    s.models.worker.request((s.port, path, s.generation), |(port, path, generation)| (generation,
        client::get(port, &path).and_then(|value| serde_json::from_value(value).map_err(|e| e.to_string()))));
}
pub fn poll(s: &mut State) -> bool {
    let mut changed = false;
    if s.models.query.text!=s.models.observed_query{s.models.observed_query=s.models.query.text.clone();s.models.cursor=0;changed=true;}
    if s.models.thread.as_ref() != s.draft_key() { s.models.thread = s.draft_key().cloned(); s.models.catalog = None; s.models.loading = false; s.models.open = false; s.models.error = None; s.models.requested = None; changed = true; }
    if let Some((generation, model, result)) = s.models.save_worker.take() {
        changed = true; s.models.saving = false;
        match result {
            Ok(_) => {
                if let Some(info) = &mut s.controls.info { info.default_model = model; }
                if generation == s.generation { use_starting(s, Starting::Inherit); }
            }
            Err(error) => s.models.error = Some(error),
        }
    }
    if s.thread.is_some() && s.controls.supports("model-controls") && s.models.catalog.is_none() && s.models.error.is_none() && !s.models.loading { refresh(s); }
    if let Some((generation, result)) = s.models.worker.take() {
        if generation == s.generation {
            s.models.loading = false; changed = true;
            match result {
                Ok(mut catalog) => {
                    catalog.models.retain(|m| !m.provider.is_empty() && !m.id.is_empty() && !m.key().contains(char::is_whitespace));
                    if s.project_draft.is_some() {
                        if let Some(info) = &mut s.controls.info { info.default_model = catalog.current.clone(); }
                        catalog.current = starting(s, catalog.current.as_ref()).cloned();
                    }
                    s.models.selected = if s.project_draft.is_some() { AUTOMATIC.into() } else { String::new() };
                    s.models.variant = "default".into();
                    if let Some(current) = &catalog.current { s.models.selected = format!("{}/{}", current.provider, current.id); s.models.variant = current.variant.clone().unwrap_or_else(|| "default".into()); }
                    if let Some(arguments) = s.models.requested.take() {
                        let mut args = arguments.split_whitespace(); let name = args.next();
                        let wanted = if s.models.variants_only { name.map(str::to_owned).or_else(|| catalog.current.as_ref().and_then(|c| c.variant.clone())) }
                            else { if let Some(name) = name { s.models.selected = name.into(); } args.next().map(str::to_owned).or_else(|| if name.is_none() { catalog.current.as_ref().and_then(|c| c.variant.clone()) } else { None }) };
                        s.models.variant = wanted.filter(|variant| catalog.models.iter().find(|m| m.key() == s.models.selected).is_some_and(|m| m.variants.contains(variant))).unwrap_or_else(|| "default".into());
                    }
                    s.models.catalog = Some(catalog);
                    if s.project_draft.is_some() {
                        let selected = if s.models.variants_only { &s.models.variant } else { &s.models.selected };
                        s.models.cursor = matches(s).iter().position(|option| &option.value == selected).unwrap_or(0);
                    }
                },
                Err(error) => s.models.error = Some(error),
            }
        }
    }
    if let Some(id) = s.models.pending.clone() {
        if let Some(item) = s.composer.outgoing.iter().find(|item| item.id == id && item.terminal()) {
            s.models.pending = None; if item.state == "submitted" { refresh(s); } changed = true;
        }
    }
    changed
}
pub fn open(s: &mut State, variant: bool, tx: &mut Tx) {
    if !supported(s) || s.models.saving { return; }
    s.models.open = true; s.models.variants_only = variant; s.models.query = TextEdit::new("");s.models.cursor=0;s.models.observed_query.clear();
    s.models.requested = None; s.models.consume = None;
    s.commands.open=false;s.commands.inline=false;
    refresh(s); tx.focus("model-query", true);
}
pub fn open_invocation(s: &mut State, name: &str, arguments: &str) {
    if !supported(s) || s.models.saving { s.composer.error = Some("Model controls are unavailable.".into()); return; }
    s.models.open = true; s.models.variants_only = !["model", "models"].contains(&name); s.models.query = TextEdit::new(""); s.models.requested = Some(arguments.into());s.models.cursor=0;s.models.observed_query.clear();
    s.models.consume = s.draft_key().and_then(|thread| s.composer.drafts.get(thread)).map(|draft| draft.text.text.clone()); refresh(s);
}
fn choice(s: &State) -> Option<String> {
    if s.project_draft.is_some() && !s.models.variants_only && s.models.selected == AUTOMATIC { return Some(AUTOMATIC.into()); }
    let model = s.models.catalog.as_ref()?.models.iter().find(|model| model.key() == s.models.selected)?;
    if s.models.variant == "default" { Some(model.key()) }
    else if model.variants.contains(&s.models.variant) && !s.models.variant.contains(char::is_whitespace) { Some(format!("{} {}", model.key(), s.models.variant)) } else { None }
}
fn use_starting(s: &mut State, starting: Starting) {
    let Some(key) = s.project_draft.clone() else { return; };
    let draft = s.composer.drafts.entry(key).or_default();
    draft.starting = starting;
    if s.models.consume.as_ref() == Some(&draft.text.text) { draft.text = TextEdit::new(""); }
    s.models.open = false;
}
fn apply(s: &mut State, save: bool) {
    if s.models.saving || s.models.loading || s.models.error.is_some() { return; }
    let Some(arguments) = choice(s) else { return; };
    if let Some(project) = s.project_draft.as_deref().and_then(|key| key.strip_prefix("project:")) {
        if !supported(s) || s.demo || s.replay_mode || s.composer_stale() { return; }
        let model = s.models.catalog.as_ref().and_then(|c| c.models.iter().find(|m| m.key() == s.models.selected)).map(|m| Current {
            provider: m.provider.clone(), id: m.id.clone(), variant: (s.models.variant != "default").then(|| s.models.variant.clone()),
        });
        if !save { use_starting(s, model.map_or(Starting::Automatic, Starting::Model)); return; }
        let path = format!("/api/chat/projects/{project}/default-model");
        s.models.saving = true;
        s.models.save_worker.request((s.port, path, s.generation, model), |(port, path, generation, model)| {
            let result = client::post(port, &path, &serde_json::json!({"defaultModel": model}));
            (generation, model, result)
        });
        return;
    }
    let consume = s.models.consume.clone();
    if let Some(id) = crate::composer::control(s, "models", &arguments, consume.as_deref()) { s.models.pending = Some(id); s.models.open = false; }
}
pub fn toolbar(s: &State) -> El {
    if !supported(s) { return el(); }
    let t = s.preferences.theme();
    let current = if s.project_draft.is_some() { starting(s, s.controls.info.as_ref().and_then(|info| info.default_model.as_ref())) }
        else { s.models.catalog.as_ref().and_then(|c| c.current.as_ref()) };
    let label = current.map_or("Select model…", |c| c.id.as_str());
    let blocked = s.draft_key().is_none_or(|id| s.composer.blocked(id) || s.draft_store.problem(id).is_some()) || s.composer_stale() || s.models.saving;
    let make = |key: &str, label: &str, name: &str, variant: bool| {
        let help=if variant{format!("{label} — Change variant / thinking effort for this session")}else{format!("{}Change model for this session",current.map_or(String::new(),|c|format!("{}/{} — ",c.provider,c.id)))};
        let mut button=row().key(key).role("button").label(name).expanded(s.models.open&&s.models.variants_only==variant).controls("session-model-dialog").help(help).help_side(rune::Side::Top).help_delay(0.35).focusable(true).min_w(0.0).shrink().h(33.05).min_h(33.05).px(8.0).gap(6.0).center_y().radius(6.0).hover_fill(t.hover).hover_motion(rune::Anim::INSTANT,rune::Anim::INSTANT).focus_ring(2.0,3.0,t.accent).frame_motion(rune::Anim::INSTANT);
        if !variant{button=button.child(crate::composer_chrome::symbol("Cpu",13.0,t.muted));}
        button.child(text(label).font(TextStyle::new(11.0,400.0).lh(17.05).tracking(0.4)).color(t.muted).min_w(0.0).shrink().truncate())
            .child(crate::composer_chrome::symbol("ChevronDown",11.0,t.muted)).disabled(blocked).opacity(if blocked{0.45}else{1.0})
            .on_press(move|s:&mut State,tx:&mut Tx|open(s,variant,tx))
    };
    let mut out = row().key("composer-model-controls").gap(3.0).center_y().min_w(0.0).shrink().child(make("select-session-model", label, "Change session model", false));
    if let Some(current) = current { out = out.child(make("select-thinking-effort", current.variant.as_deref().filter(|v|*v!="default").unwrap_or("Default"), "Change session variant", true)); }
    out
}
#[derive(Clone)]
struct MenuChoice { key:String, title:String, detail:String, value:String }
fn matches(s:&State)->Vec<MenuChoice> {
    let Some(catalog)=&s.models.catalog else{return vec![];};
    let query=s.models.query.text.trim().to_lowercase();
    if s.models.variants_only {
        let Some(model)=catalog.models.iter().find(|model|model.key()==s.models.selected)else{return vec![];};
        std::iter::once("default").chain(model.variants.iter().map(String::as_str).filter(|v|*v!="default"))
            .enumerate().filter_map(|(i,value)|{
                let title=if value=="default"{"Default variant".into()}else{value.to_owned()};
                title.to_lowercase().contains(&query).then(||MenuChoice{key:format!("model-variant-{i}"),title,detail:String::new(),value:value.into()})
            }).collect()
    }else{
        let mut options: Vec<_> = catalog.models.iter().enumerate().filter(|(_,model)|format!("{} {}",model.name,model.key()).to_lowercase().contains(&query))
            .map(|(i,model)|MenuChoice{key:format!("model-option-{i}"),title:model.name.clone(),detail:model.key(),value:model.key()}).collect();
        if s.project_draft.is_some() && "automatic".contains(&query) {
            options.insert(0, MenuChoice { key:"model-auto".into(), title:AUTOMATIC.into(), detail:"Let Kimaki choose".into(), value:AUTOMATIC.into() });
        }
        options
    }
}
fn choose(s:&mut State,option:&MenuChoice,tx:&mut Tx){
    if s.models.saving||s.models.loading||s.models.error.is_some(){return;}
    if s.models.variants_only{s.models.variant=option.value.clone();}
    else if s.models.selected!=option.value{s.models.selected=option.value.clone();s.models.variant="default".into();}
    // Pointer selection stays local; Enter also applies the highlighted choice.
    tx.focus("model-query",true);
}
fn menu_key(s:&mut State,event:&rune::KeyEvent,tx:&mut Tx)->bool{
    if event.mods.cmd||event.mods.ctrl||event.mods.alt||s.models.query.is_composing(){return false;}
    let options=matches(s);let count=options.len();
    if count==0||s.models.loading||s.models.error.is_some(){return false;}
    match event.key{
        rune::Key::Down=>s.models.cursor=(s.models.cursor+1)%count,
        rune::Key::Up=>s.models.cursor=(s.models.cursor+count-1)%count,
        rune::Key::Enter if !event.mods.shift=>{choose(s,&options[s.models.cursor.min(count-1)],tx);apply(s,false);return true;},
        _=>return false,
    }
    tx.scroll_into_view(&options[s.models.cursor].key);true
}
fn menu_action(s:&State,key:&str,label:&str,primary:bool,disabled:bool,action:impl Fn(&mut State,&mut Tx)+'static)->El{
    let t=s.preferences.theme();
    el().key(key).role("button").label(label).focusable(true).disabled(disabled).min_h(32.0).px(10.0).center().radius(6.0)
        .fill(if primary{t.accent}else{t.surface}).hover_fill(if primary{crate::appearance::mix(t.accent,rune::Color::WHITE,0.85)}else{t.row})
        .opacity(if disabled{0.45}else{1.0}).hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,2.0,t.ink)
        .child(text(label).font(TextStyle::new(11.0,if primary{500.0}else{400.0}).lh(17.05)).color(if primary{crate::appearance::hex("#261c2a")}else{t.muted})).on_press(action)
}
pub fn modal(s: &State) -> El {
    if !s.models.open{return el();}let t=s.preferences.theme();let variants=s.models.variants_only;
    let options=matches(s);
    let active=if s.models.loading||s.models.error.is_some(){String::new()}else{options.get(s.models.cursor.min(options.len().saturating_sub(1))).map_or(String::new(),|option|option.key.clone())};
    let mut body=col().key("model-options").role("listbox").label(if variants{"Model variants and thinking effort"}else{"Available models"}).w_full().min_h(0.0).max_h(180.0).scroll(ScrollSpec::default());
    if let Some(error)=&s.models.error{body=body.child(text(error).role("alert").font(TextStyle::new(11.0,400.0).lh(17.05)).color(t.danger).w_full().wrap())
        .child(controls::button(s,"model-retry","Retry",|s,_|refresh(s)));}
    else if s.models.loading{body=body.child(text("Loading available models…").role("status").font(TextStyle::new(11.0,400.0).lh(17.05)).color(t.subtle).padding(8.0));}
    else{
        if options.is_empty(){
            let unavailable=variants&&s.models.catalog.as_ref().is_none_or(|catalog|!catalog.models.iter().any(|m|m.key()==s.models.selected));
            body=body.child(text(if unavailable{"The current session model is unavailable. Use the model menu first."}else if variants{"No matching variants."}else{"No matching enabled models."})
                .role("status").font(TextStyle::new(11.0,400.0).lh(17.05)).color(t.subtle).w_full().padding(8.0).wrap());
        }
        for (position,option)in options.into_iter().enumerate(){
            let selected=if variants{s.models.variant==option.value}else{s.models.selected==option.value};
            let highlighted=option.key==active;
            let mut item=col().key(&option.key).role("option").label(format!("{}{}",option.title,if option.detail.is_empty(){String::new()}else{format!(" · {}",option.detail)})).a11y_selected(selected).focusable(false)
                .w_full().padding(9.0).gap(4.0).radius(6.0).fill(if highlighted||selected{t.row}else{t.surface}).hover_fill(t.row).border(if highlighted{1.0}else{0.0},t.rule).frame_motion(Anim::INSTANT)
                .child(row().w_full().gap(8.0).center_y().child(text(&option.title).font(TextStyle::new(12.0,500.0).lh(18.6)).color(t.text).grow(1.0).min_w(0.0).truncate())
                    .child(text(if selected{"✓"}else{""}).font(TextStyle::new(12.0,400.0)).color(t.ink).w(14.0).a11y_hidden()));
            if !option.detail.is_empty(){item=item.child(text(&option.detail).font(TextStyle::new(10.0,400.0).lh(15.5)).color(t.subtle).w_full().truncate());}
            body=body.child(item.on_hover(move|s:&mut State|s.models.cursor=position).on_press(move|s:&mut State,tx:&mut Tx|choose(s,&option,tx)));
        }
    }
    let project = s.project_draft.is_some();
    let blocked=choice(s).is_none()||s.models.loading||s.models.saving||s.models.error.is_some()||s.composer_stale()||s.draft_key().is_none_or(|id|s.composer.blocked(id)||s.draft_store.problem(id).is_some());
    let summary=choice(s).unwrap_or_else(||"Choose a model".into());
    // Anchor in the workspace overlay, never in the composer's measured flow:
    // opening a selector must not shrink the transcript or shift its reading position.
    col().key("session-model-dialog").role("dialog").label(if variants{"Switch model variant"}else{"Switch session model"}).w(520.0).max_h(360.0).padding(7.0).radius(10.0).fill(t.surface).border(1.0,t.rule)
        .anchored_fit("composer-box",Side::Top,Align::Start,8.0)
        .transition(Transition::offset(0.0,10.0).combined(Transition::opacity()))
        .transition_motion(Curve::tween(0.18,Easing::cubic(0.22,1.0,0.36,1.0)),Curve::tween(0.12,Easing::EASE_OUT))
        .focus_return(if variants{"select-thinking-effort"}else{"select-session-model"}).modal_tx(true,|s:&mut State,_|if !s.models.saving{s.models.open=false})
        .on_mount(|_:&mut State,tx:&mut Tx|tx.focus("model-query",true))
        .child(row().w_full().h(28.0).px(8.0).gap(8.0).center_y()
            .child(text(if variants{"Variants & thinking effort"}else if project{"Starting model"}else{"Session models"}).font(TextStyle::new(11.0,500.0).lh(17.05)).color(t.muted).grow(1.0).min_w(0.0))
            .child(text("↑ ↓ · Enter apply · Esc close").font(TextStyle::new(10.0,400.0).lh(15.5)).color(t.subtle)))
        .child(text_input(&s.models.query,TextStyle::new(12.0,400.0).lh(18.6)).key("model-query").label(if variants{"Find a variant or thinking effort"}else{"Find a model"})
            .placeholder(if variants{"Search variants and thinking effort…"}else{"Search models and providers…"},t.subtle).color(t.text).w_full().h(34.0).padding(8.0).mb(6.0).radius(6.0).fill(t.row).border(1.0,t.rule).focus_ring(1.0,0.0,crate::appearance::mix(t.accent,t.rule,0.28)).single_line()
            .expanded(true).controls("model-options").active_descendant(active).on_edit(|s:&mut State|&mut s.models.query).on_input_key(menu_key))
        .child(text(summary).key("model-selection-summary").font(TextStyle::new(10.0,400.0).lh(15.5)).color(t.subtle).w_full().mb(8.0).truncate())
        .child(body)
        .child(row().w_full().mt(8.0).pt(8.0).gap(8.0).center_y().border_sides([1.0,0.0,0.0,0.0],t.rule)
            .child(if project { menu_action(s,"model-default",if s.models.saving{"Saving…"}else{"Default for all new threads"},false,blocked,|s,_|apply(s,true)) }
                else { text("Session only · next step · no prompt sent").font(TextStyle::new(10.0,400.0).lh(15.5)).color(t.subtle).grow(1.0).min_w(0.0).wrap() })
            .child(menu_action(s,"model-cancel","Cancel",false,s.models.saving,|s,_|s.models.open=false))
            .child(menu_action(s,"model-apply",if project{"Use once"}else{"Apply to session"},true,blocked,|s,_|apply(s,false))))
}

#[cfg(test)] mod tests {
    use super::*;
    fn keyboard_fixture() -> State {
        let mut s=crate::initial();
        // Port zero cannot reach a running bridge. Only inspect journalled intent.
        s.demo=false;s.replay_mode=false;s.transcript_stale=false;s.port=0;
        s.thread=Some("1580548865910898688".into());
        s.controls.info=Some(serde_json::from_value(serde_json::json!({"protocol":1,"actor":"local-operator","capabilities":["model-controls"]})).unwrap());
        s.composer=crate::composer::Composer::new(true);
        *s.composer.test_journal()=std::env::temp_dir().join(format!("rune-model-keys-{}",uuid::Uuid::new_v4()));
        s.models.open=true;s.models.selected="fixture/balanced".into();s.models.variant="high".into();
        s.models.catalog=Some(Catalog{current:None,models:vec![
            Model{provider:"fixture".into(),id:"balanced".into(),name:"Balanced".into(),variants:vec!["low".into(),"high".into()]},
            Model{provider:"other".into(),id:"fast".into(),name:"Fast".into(),variants:vec![]},
        ]});s
    }
    fn clean_journal(s:&mut State){
        let journal=s.composer.test_journal().clone();
        for item in &s.composer.outgoing{std::fs::remove_file(journal.join(format!("{}.json",item.id))).unwrap();}
        if journal.exists(){std::fs::remove_dir(journal).unwrap();}
    }
    #[test] fn starting_choice_preserves_prompt_and_distinguishes_automatic_from_inheritance() {
        let mut s = keyboard_fixture();
        let key = "project:1580548865910898688".to_string();
        s.thread = None; s.project_draft = Some(key.clone());
        s.controls.info.as_mut().unwrap().capabilities.push("initial-model".into());
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        s.chat_header.accept_snapshot(&serde_json::from_value(serde_json::json!({"projects":[],"health":"connected","lastSuccessAt":now})).unwrap(), 0.0);
        s.composer.drafts.entry(key.clone()).or_default().text = TextEdit::new("First prompt");
        apply(&mut s, false);
        let mut body = serde_json::json!({});
        s.composer.drafts[&key].starting.submit(&mut body);
        assert_eq!(body["initialModel"], serde_json::json!({"providerID":"fixture","id":"balanced","variant":"high"}));
        assert_eq!(s.composer.drafts[&key].text.text, "First prompt");
        assert!(s.composer.outgoing.is_empty());
        s.models.selected = AUTOMATIC.into();
        apply(&mut s, false);
        s.composer.drafts[&key].starting.submit(&mut body);
        assert_eq!(body.get("initialModel"), Some(&serde_json::Value::Null));
        let mut inherited = serde_json::json!({});
        Starting::Inherit.submit(&mut inherited);
        assert!(inherited.get("initialModel").is_none());
        clean_journal(&mut s);
    }
    #[test] fn opening_model_and_variant_popups_does_not_move_the_chat_or_composer(){
        for size in [(1440.0,940.0),(430.0,800.0),(900.0,420.0)]{
            for (variants,expanded) in [(false,false),(true,false),(false,true),(true,true)]{
                let mut s=keyboard_fixture();s.models.open=false;s.models.variants_only=variants;
                s.composer.expanded=expanded;
                s.models.catalog.as_mut().unwrap().current=Some(Current{provider:"fixture".into(),id:"balanced".into(),variant:Some("high".into())});
                s.composer.drafts.insert(s.thread.clone().unwrap(),crate::composer::Draft{text:TextEdit::new("Keep my draft"),..Default::default()});
                let mut rt=rune::Runtime::new(s,crate::ui::view,size,rune::Env::new(true,1.0));
                rt.set_system_reduced_motion(true);for _ in 0..3{rt.frame(0.0);}
                let transcript=rt.presented("transcript-host").map(|value|value.0);
                let composer=rt.presented("composer-box").unwrap().0;
                rt.update(|s,_|s.models.open=true);for _ in 0..3{rt.frame(0.0);}
                assert_eq!(rt.presented("transcript-host").map(|value|value.0),transcript,"popup must not resize the transcript at {size:?}");
                assert_eq!(rt.presented("composer-box").unwrap().0,composer,"popup must not move the composer at {size:?}");
                assert!(rt.find("model-query").is_some(),"search must be reachable at {size:?}: {:?}",rt.presented("session-model-dialog"));
                assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("model-query")&&e.focused));
                let popup=rt.presented("session-model-dialog").unwrap().0;
                assert!(popup[0]>=0.0&&popup[1]>=0.0&&popup[0]+popup[2]<=size.0&&popup[1]+popup[3]<=size.1,"popup must stay inside the window: {popup:?}");
                rt.key(rune::KeyEvent{key:rune::Key::Escape,mods:Default::default()});rt.frame(0.0);
                assert!(!rt.state.models.open);
                assert_eq!(rt.presented("transcript-host").map(|value|value.0),transcript);
                let trigger=if variants{"select-thinking-effort"}else{"select-session-model"};
                assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some(trigger)&&e.focused));
                assert_eq!(rt.state.composer.drafts[rt.state.thread.as_ref().unwrap()].text.text,"Keep my draft");
                rt.update(|s,_|s.models.open=true);for _ in 0..3{rt.frame(0.0);}
                rt.pointer_down(1.0,1.0);rt.pointer_up(1.0,1.0);rt.frame(0.0);
                assert!(!rt.state.models.open);assert!(rt.state.composer.outgoing.is_empty());
                clean_journal(&mut rt.state);
            }
        }
    }
    #[test] fn enter_applies_searched_models_and_variants_and_preserves_same_model_effort(){
        for (variants,query,expected)in [(false,"other","/models other/fast"),(false,"balanced","/models fixture/balanced high"),(true,"low","/models fixture/balanced low"),(true,"default","/models fixture/balanced")]{
            let mut s=keyboard_fixture();s.models.variants_only=variants;s.models.query=TextEdit::new(query);
            assert!(menu_key(&mut s,&rune::KeyEvent{key:rune::Key::Enter,mods:Default::default()},&mut Tx::default()));
            assert_eq!(s.composer.outgoing.len(),1);assert_eq!(s.composer.outgoing[0].text,expected);
            assert!(!s.models.open);assert!(s.models.pending.is_some());clean_journal(&mut s);
        }
    }
    #[test] fn arrows_choose_the_enter_target_while_pointer_selection_stays_local(){
        let mut s=keyboard_fixture();let mut tx=Tx::default();
        let options=matches(&s);choose(&mut s,&options[0],&mut tx);assert!(s.composer.outgoing.is_empty());
        assert!(menu_key(&mut s,&rune::KeyEvent{key:rune::Key::Down,mods:Default::default()},&mut tx));
        assert!(menu_key(&mut s,&rune::KeyEvent{key:rune::Key::Enter,mods:Default::default()},&mut tx));
        assert_eq!(s.composer.outgoing[0].text,"/models other/fast");clean_journal(&mut s);
    }
    #[test] fn enter_does_not_apply_modified_empty_loading_or_failed_menus(){
        let mut s=keyboard_fixture();let mut tx=Tx::default();
        for mods in [rune::Mods{ctrl:true,..Default::default()},rune::Mods{cmd:true,..Default::default()},rune::Mods{alt:true,..Default::default()},rune::Mods{shift:true,..Default::default()}]{
            assert!(!menu_key(&mut s,&rune::KeyEvent{key:rune::Key::Enter,mods},&mut tx));
        }
        let enter=rune::KeyEvent{key:rune::Key::Enter,mods:Default::default()};
        s.models.query=TextEdit::new("missing");assert!(!menu_key(&mut s,&enter,&mut tx));
        s.models.query=TextEdit::new("");s.models.loading=true;assert!(!menu_key(&mut s,&enter,&mut tx));
        s.models.loading=false;s.models.error=Some("Unavailable".into());assert!(!menu_key(&mut s,&enter,&mut tx));
        assert!(s.composer.outgoing.is_empty());assert!(s.models.open);clean_journal(&mut s);
    }
    #[test] fn model_controls_only_emit_catalogued_models_and_variants() {
        let mut s = crate::initial(); s.models.catalog = Some(Catalog { current: None, models: vec![Model { provider: "fixture".into(), id: "balanced".into(), name: "Balanced".into(), variants: vec!["high".into()] }] });
        s.models.selected = "fixture/balanced".into(); assert_eq!(choice(&s).as_deref(), Some("fixture/balanced"));
        s.models.variant = "high".into(); assert_eq!(choice(&s).as_deref(), Some("fixture/balanced high"));
        s.models.variant = "not-a-variant".into(); assert!(choice(&s).is_none());
        s.models.selected = "other/unknown".into(); assert!(choice(&s).is_none());
    }
    #[test] fn both_menu_modes_filter_their_own_choices_without_changing_selection(){
        let mut s=crate::initial();s.models.catalog=Some(Catalog{current:None,models:vec![Model{provider:"fixture".into(),id:"balanced".into(),name:"Balanced".into(),variants:vec!["low".into(),"high".into()]}]});
        s.models.selected="fixture/balanced".into();s.models.variant="high".into();
        s.models.query=TextEdit::new("FIXTURE");assert_eq!(matches(&s).len(),1);
        s.models.variants_only=true;s.models.query=TextEdit::new("HI");let options=matches(&s);assert_eq!(options.len(),1);assert_eq!(options[0].value,"high");
        s.models.query=TextEdit::new("Default");assert_eq!(matches(&s)[0].value,"default");
        s.models.query=TextEdit::new("missing");assert!(matches(&s).is_empty());assert_eq!(s.models.variant,"high");assert!(s.composer.outgoing.is_empty());
    }
}
