use crate::{State, client, session_controls as controls};
use rune::{El, Latest, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use serde::Deserialize;

#[derive(Clone, Deserialize)]
pub struct Model { #[serde(rename="providerID")] pub provider: String, pub id: String, pub name: String, #[serde(default)] pub variants: Vec<String> }
impl Model { fn key(&self) -> String { format!("{}/{}", self.provider, self.id) } }
#[derive(Clone, Deserialize)]
pub struct Current { #[serde(rename="providerID")] pub provider: String, pub id: String, pub variant: Option<String> }
#[derive(Deserialize)] pub struct Catalog { pub current: Option<Current>, pub models: Vec<Model> }
pub struct Picker {
    pub worker: Latest<(u64, Result<Catalog, String>)>, pub open: bool, variants_only: bool,
    catalog: Option<Catalog>, thread: Option<String>, loading: bool, error: Option<String>,
    query: TextEdit, selected: String, variant: String, pending: Option<String>, requested: Option<String>, consume: Option<String>,
}
impl Picker { pub fn new() -> Self { Self { worker: Latest::default(), open: false, variants_only: false, catalog: None, thread: None, loading: false, error: None, query: TextEdit::new(""), selected: String::new(), variant: "default".into(), pending: None, requested: None, consume: None } } }
fn refresh(s: &mut State) {
    let Some(thread) = s.thread.clone() else { return; };
    if !s.controls.supports("model-controls") || s.models.loading { return; }
    s.models.thread = Some(thread.clone()); s.models.loading = true; s.models.error = None;
    s.models.worker.request((s.port, thread, s.generation), |(port, thread, generation)| (generation,
        client::get(port, &format!("/api/chat/threads/{thread}/models")).and_then(|value| serde_json::from_value(value).map_err(|e| e.to_string()))));
}
pub fn poll(s: &mut State) -> bool {
    let mut changed = false;
    if s.models.thread != s.thread { s.models.thread = s.thread.clone(); s.models.catalog = None; s.models.loading = false; s.models.open = false; s.models.error = None; changed = true; if s.thread.is_some() { refresh(s); } }
    if s.thread.is_some() && s.controls.supports("model-controls") && s.models.catalog.is_none() && s.models.error.is_none() && !s.models.loading { refresh(s); }
    if let Some((generation, result)) = s.models.worker.take() {
        if generation == s.generation {
            s.models.loading = false; changed = true;
            match result {
                Ok(mut catalog) => {
                    catalog.models.retain(|m| !m.provider.is_empty() && !m.id.is_empty() && !m.key().contains(char::is_whitespace));
                    if let Some(current) = &catalog.current { s.models.selected = format!("{}/{}", current.provider, current.id); s.models.variant = current.variant.clone().unwrap_or_else(|| "default".into()); }
                    if let Some(arguments) = s.models.requested.take() {
                        let mut args = arguments.split_whitespace(); let name = args.next();
                        let wanted = if s.models.variants_only { name.map(str::to_owned).or_else(|| catalog.current.as_ref().and_then(|c| c.variant.clone())) }
                            else { if let Some(name) = name { s.models.selected = name.into(); } args.next().map(str::to_owned).or_else(|| if name.is_none() { catalog.current.as_ref().and_then(|c| c.variant.clone()) } else { None }) };
                        s.models.variant = wanted.filter(|variant| catalog.models.iter().find(|m| m.key() == s.models.selected).is_some_and(|m| m.variants.contains(variant))).unwrap_or_else(|| "default".into());
                    }
                    s.models.catalog = Some(catalog);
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
    if !s.controls.supports("model-controls") || s.thread.is_none() { return; }
    s.models.open = true; s.models.variants_only = variant; s.models.query = TextEdit::new("");
    s.models.requested = None; s.models.consume = None;
    refresh(s); tx.focus(if variant { "model-cancel" } else { "model-query" }, true);
}
pub fn open_invocation(s: &mut State, name: &str, arguments: &str) {
    if !s.controls.supports("model-controls") { s.composer.error = Some("This bridge does not support model controls.".into()); return; }
    s.models.open = true; s.models.variants_only = !["model", "models"].contains(&name); s.models.query = TextEdit::new(""); s.models.requested = Some(arguments.into());
    s.models.consume = s.thread.as_ref().and_then(|thread| s.composer.drafts.get(thread)).map(|draft| draft.text.text.clone()); refresh(s);
}
fn choice(s: &State) -> Option<String> {
    let model = s.models.catalog.as_ref()?.models.iter().find(|model| model.key() == s.models.selected)?;
    if s.models.variant == "default" { Some(model.key()) }
    else if model.variants.contains(&s.models.variant) && !s.models.variant.contains(char::is_whitespace) { Some(format!("{} {}", model.key(), s.models.variant)) } else { None }
}
fn apply(s: &mut State) {
    let Some(arguments) = choice(s) else { return; };
    let consume = s.models.consume.clone();
    if let Some(id) = crate::composer::control(s, "models", &arguments, consume.as_deref()) { s.models.pending = Some(id); s.models.open = false; }
}
pub fn toolbar(s: &State) -> El {
    if s.thread.is_none() || !s.controls.supports("model-controls") { return el(); }
    let t = s.preferences.theme();
    let current = s.models.catalog.as_ref().and_then(|c| c.current.as_ref());
    let label = current.map_or("Select model…", |c| c.id.as_str());
    let blocked = s.thread.as_ref().is_none_or(|id| s.composer.blocked(id) || s.draft_store.problem(id).is_some()) || s.transcript_stale;
    let make = |key: &str, label: &str, name: &str, variant: bool| {
        let help=if variant{format!("{label} — Change variant / thinking effort for this session")}else{format!("{}Change model for this session",current.map_or(String::new(),|c|format!("{}/{} — ",c.provider,c.id)))};
        let mut button=row().key(key).role("button").label(name).help(help).help_side(rune::Side::Top).help_delay(0.35).focusable(true).min_w(0.0).shrink().h(33.05).min_h(33.05).px(8.0).gap(6.0).center_y().radius(6.0).hover_fill(t.hover).hover_motion(rune::Anim::INSTANT,rune::Anim::INSTANT).focus_ring(2.0,3.0,t.accent).frame_motion(rune::Anim::INSTANT);
        if !variant{button=button.child(crate::composer_chrome::symbol("Cpu",13.0,t.muted));}
        button.child(text(label).font(TextStyle::new(11.0,400.0).lh(17.05).tracking(0.4)).color(t.muted).min_w(0.0).shrink().truncate())
            .child(crate::composer_chrome::symbol("ChevronDown",11.0,t.muted)).disabled(blocked).opacity(if blocked{0.45}else{1.0})
            .on_press(move|s:&mut State,tx:&mut Tx|open(s,variant,tx))
    };
    let mut out = row().key("composer-model-controls").gap(3.0).center_y().min_w(0.0).shrink().child(make("select-session-model", label, "Change session model", false));
    if let Some(current) = current { out = out.child(make("select-thinking-effort", current.variant.as_deref().filter(|v|*v!="default").unwrap_or("Default"), "Change session variant", true)); }
    out
}
pub fn modal(s: &State) -> El {
    if !s.models.open { return el(); } let t = s.preferences.theme();
    let mut body = col().w_full().max_h(480.0).min_h(0.0).scroll(ScrollSpec::default()).gap(4.0);
    if let Some(error) = &s.models.error { body = body.child(text(error.clone()).role("alert").font(TextStyle::new(12.0, 400.0)).color(t.danger).w_full().wrap())
        .child(controls::button(s, "model-retry", "Retry", |s, _| refresh(s))); }
    else if s.models.loading { body = body.child(text("Loading available models…").role("status").font(TextStyle::new(12.0, 400.0)).color(t.subtle)); }
    else if let Some(catalog) = &s.models.catalog {
        let query = s.models.query.text.to_lowercase(); let mut matches = 0;
        if !s.models.variants_only {
            for (i, model) in catalog.models.iter().enumerate().filter(|(_, model)| format!("{} {}", model.name, model.key()).to_lowercase().contains(&query)) {
                matches += 1; let id = model.key(); let selected = id == s.models.selected;
                body = body.child(controls::button(s, &format!("model-option-{i}"), &model.name, move |s, _| { s.models.selected = id.clone(); s.models.variant = "default".into(); })
                    .checked(selected).label(format!("{} · {}", model.name, model.key())).help(model.key()).w_full().py(10.0).fill(if selected { t.row } else { t.surface }).border(if selected { 1.0 } else { 0.0 }, t.accent)
                    .child(text(model.key()).font(TextStyle::new(10.0, 400.0)).color(t.subtle)));
            }
            if matches == 0 { body = body.child(text("No matching enabled models.").font(TextStyle::new(12.0, 400.0)).color(t.subtle)); }
        }
        if let Some(model) = catalog.models.iter().find(|model| model.key() == s.models.selected) {
            body = body.child(text(model.key()).font(TextStyle::new(12.0, 500.0)).color(t.text).w_full().wrap().pt(16.0));
            for (i, variant) in std::iter::once("default").chain(model.variants.iter().map(String::as_str).filter(|v| *v != "default")).enumerate() {
                let value = variant.to_owned(); let selected = s.models.variant == variant;
                body = body.child(controls::button(s, &format!("model-variant-{i}"), if variant == "default" { "Default variant" } else { variant }, move |s, _| s.models.variant = value.clone())
                    .checked(selected).fill(if selected { t.row } else { t.surface }));
            }
        } else if s.models.variants_only { body = body.child(text("The current session model is unavailable. Use the model picker first.").role("status").font(TextStyle::new(12.0, 400.0)).color(t.subtle).w_full().wrap()); }
    }
    let mut dialog = col().w_full().max_w(620.0).max_h(820.0).padding(20.0).gap(12.0).radius(12.0).fill(t.surface).border(1.0, t.rule)
        .child(text(if s.models.variants_only { "Switch model variant" } else { "Switch session model" }).font(TextStyle::new(14.0, 500.0)).color(t.text))
        .child(text("Applies to this session only, from its next step. Does not send a prompt or interrupt the agent. The change is recorded in the conversation.").font(TextStyle::new(12.0, 400.0).lh(19.2)).color(t.subtle).w_full().wrap());
    if !s.models.variants_only { dialog = dialog.child(text_input(&s.models.query, TextStyle::new(13.0, 400.0)).key("model-query").label("Find a model").placeholder("Search models and providers…", t.subtle).color(t.text).w_full().h(40.0).padding(10.0).radius(6.0).fill(t.row).focus_ring(2.0, 2.0, t.ink).single_line().on_edit(|s: &mut State| &mut s.models.query)); }
    let blocked = choice(s).is_none() || s.models.loading || s.models.error.is_some() || s.transcript_stale || s.thread.as_ref().is_none_or(|id| s.composer.blocked(id) || s.draft_store.problem(id).is_some());
    dialog = dialog.child(body).child(row().w_full().gap(12.0).pt(16.0).border_sides([1.0, 0.0, 0.0, 0.0], t.rule)
        .child(controls::button(s, "model-cancel", "Cancel", |s, _| s.models.open = false))
        .child(controls::button(s, "model-apply", "Apply to session", |s, _| apply(s)).disabled(blocked)));
    el().key("session-model-dialog").role("dialog").label("Session model and thinking effort").absolute(0.0, 0.0).w_full().h_full().padding(32.0).center().fill(crate::appearance::hex("#000000").alpha(0.5))
        .focus_return(if s.models.variants_only { "select-thinking-effort" } else { "select-session-model" }).modal_tx(true, |s: &mut State, _: &mut Tx| s.models.open = false)
        .on_mount(|s: &mut State, tx: &mut Tx| tx.focus(if s.models.variants_only { "model-cancel" } else { "model-query" }, true)).child(dialog)
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn model_controls_only_emit_catalogued_models_and_variants() {
        let mut s = crate::initial(); s.models.catalog = Some(Catalog { current: None, models: vec![Model { provider: "fixture".into(), id: "balanced".into(), name: "Balanced".into(), variants: vec!["high".into()] }] });
        s.models.selected = "fixture/balanced".into(); assert_eq!(choice(&s).as_deref(), Some("fixture/balanced"));
        s.models.variant = "high".into(); assert_eq!(choice(&s).as_deref(), Some("fixture/balanced high"));
        s.models.variant = "not-a-variant".into(); assert!(choice(&s).is_none());
        s.models.selected = "other/unknown".into(); assert!(choice(&s).is_none());
    }
}
