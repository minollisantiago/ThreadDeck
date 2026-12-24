//! Full-width search replaces the visible document, not the project browser.
//! The covered document stays mounted/inert so drafts and scroll state survive.
use crate::{State, finder::{self, Mode}, shell};
use rune::{El, ScrollSpec, TextStyle, Tx, col, el, row, text, text_input};

fn font(size: f32) -> TextStyle { TextStyle::new(size, 400.0).lh(size * 1.55) }
fn tool(s: &State, key: &str, label: &str, name: &str, action: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    el().key(key).role("button").label(label).help(label).focusable(true).size(36.0, 36.0).center().radius(8.0)
        .hover_fill(t.row).focus_ring(2.0, 2.0, t.ink).child(shell::icon(s, name, 18.0, t.muted)).on_press(action)
}
fn mode(s: &mut State, mode: Mode, tx: &mut Tx) {
    if s.finder.mode != mode {
        let query = s.finder.query.text.clone();
        if mode == Mode::History { crate::history_search::activate(s, tx); } else { finder::activate(s, tx); }
        s.finder.query.replace_text(&query);
        if mode == Mode::History { s.search.invalidate(); } else { s.finder.rank(); }
    }
    tx.focus("thread-search", true);
}
pub(crate) fn cycle_scope(s: &mut State, tx: &mut Tx) {
    mode(s, if s.finder.mode == Mode::Titles { Mode::History } else { Mode::Titles }, tx);
}
fn keyboard_hints(s: &State) -> El {
    let t = s.preferences.theme();
    let mut footer = row().key("search-keyboard-hints").role("group").label("Search keyboard shortcuts")
        .w_full().px(28.0).py(14.0).gap(16.0).center_y().flex_wrap();
    // Electron's Kbd: 20px high/min-width, 4px radius/padding, 12px/16px
    // medium system sans, shared rule border and hover-surface background.
    for (key, keys, label) in [
        ("navigate", "↑ ↓", "Navigate"), ("open", "Enter", "Open"),
        ("return", "Esc", "Return"), ("scope", "Ctrl K", "Toggle titles / history"),
        ("tabs", "Ctrl Tab", "Switch search tabs"),
    ] {
        footer = footer.child(row().key(format!("search-hint-{key}")).gap(6.0).center_y()
            .child(el().key(format!("search-keycap-{key}")).h(20.0).min_w(20.0).px(4.0).center().radius(4.0).border(1.0, t.rule).fill(t.hover)
                .child(text(keys).font(TextStyle::new(12.0, 500.0).lh(16.0).family(rune::Family::Named("Segoe UI, Roboto, Helvetica Neue, Noto Sans, Arial"))).color(t.muted)))
            .child(text(label).font(font(11.0)).color(t.subtle)));
    }
    footer
}
fn edited(s: &mut State, _: &mut Tx) {
    s.finder.selected = 0;
    if s.finder.mode == Mode::History { s.search.invalidate(); } else { s.finder.rank(); }
}
pub fn view(s: &State) -> El {
    let t = s.preferences.theme(); let history = s.finder.mode == Mode::History;
    let rows: Vec<_> = if history {
        s.search.hits().iter().take(100).map(|hit| (hit.title.clone(), hit.project.clone(), hit.excerpt.clone())).collect()
    } else {
        s.finder.hits.iter().filter_map(|hit| {
            let project = s.projects.get(hit.project)?; let session = project.sessions.get(hit.session)?;
            Some((session.title.clone(), project.name.clone(), String::new()))
        }).collect()
    };
    let selected = s.finder.selected.min(rows.len().saturating_sub(1));
    let mut tabs = row().gap(6.0).flex_wrap().min_w(0.0).role("group").label("Search scope");
    for (key, label, target, icon) in [("search-scope-threads", "Threads", Mode::Titles, "MessagesSquare"), ("search-scope-messages", "Published messages", Mode::History, "SearchCode")] {
        let active = s.finder.mode == target;
        tabs = tabs.child(row().key(key).role("button").label(label).checked(active).focusable(true).h(36.0).px(12.0).gap(8.0).center_y().radius(8.0)
            .fill(if active { t.row } else { t.surface }).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
            .child(shell::icon(s, icon, 15.0, if active { t.ink } else { t.muted }))
            .child(text(label).font(font(12.0)).color(if active { t.text } else { t.muted }))
            .on_press(move |s: &mut State, tx: &mut Tx| mode(s, target, tx)));
    }
    let input = text_input(&s.finder.query, font(15.0)).key("thread-search").label(if history { "Search published messages" } else { "Search thread titles and projects" })
        .role("combobox").single_line().expanded(!rows.is_empty()).controls("finder-results")
        .active_descendant(if rows.is_empty() { String::new() } else { format!("finder-hit-{selected}") })
        .described_by("finder-count").placeholder(if history { "Find text inside published conversations…" } else { "Search all thread titles and projects…" }, t.subtle)
        .color(t.text).w_full().h(52.0).pl(46.0).pr(48.0).py(12.0).radius(10.0).fill(t.surface).border(1.0, t.rule).focus_ring(2.0, 1.0, t.ink)
        .on_edit(|s: &mut State| &mut s.finder.query).on_input_change(edited).on_input_key(finder::input_key)
        .on_submit(|s: &mut State, tx: &mut Tx| finder::open(s, s.finder.selected, tx));
    let mut query = el().w_full().h(52.0).child(input).child(shell::icon(s, "Search", 19.0, t.muted).absolute(15.0, 16.0));
    if !s.finder.query.text.is_empty() {
        query = query.child(tool(s, "finder-clear", "Clear search", "X", |s, tx| { s.finder.query.clear(); edited(s, tx); tx.focus("thread-search", true); }).pin(None, Some(8.0), Some(8.0), None));
    }
    let count = if history {
        if s.search.loading { "Searching published messages…".into() }
        else { format!("{} {} · {} conversations indexed{}", rows.len(), if rows.len() == 1 { "result" } else { "results" }, s.search.data.as_ref().map_or(0, |d| d.indexed),
            if s.search.data.as_ref().is_some_and(|d| d.indexing) { " · indexing continues" } else { "" }) }
    } else { format!("{} matching {} · all projects{}", s.finder.total, if s.finder.total == 1 { "thread" } else { "threads" }, if s.finder.total > rows.len() { " · showing first 100" } else { "" }) };
    let mut body = col().w_full().max_w(960.0).gap(10.0);
    if let Some(error) = s.search.error.as_ref().filter(|_| history) {
        body = body.child(row().w_full().gap(12.0).center_y().padding(12.0).radius(8.0).fill(crate::appearance::mix(t.warning, t.surface, 0.08))
            .child(text(error).key("search-error").role("alert").font(font(12.0)).color(t.warning).grow(1.0).min_w(0.0).wrap())
            .child(tool(s, "search-retry", "Retry published-message search", "RefreshCw", |s, tx| { s.search.invalidate(); tx.focus("thread-search", true); })));
    }
    let mut results = col().key("finder-results").role("listbox").label("Matching conversations").w_full().gap(6.0);
    for (index, (title, project, excerpt)) in rows.iter().enumerate() {
        let active = index == selected;
        let mut card = col().key(format!("finder-hit-{index}")).role("option").label(format!("{title} · {project}{}", if history { format!(" · {excerpt}") } else { String::new() }))
            .a11y_selected(active).focusable(true).focus_ring(2.0, 1.0, t.ink).w_full().padding(18.0).gap(9.0).radius(10.0)
            .fill(if active { t.row } else { t.surface }).hover_fill(t.row)
            .on_hover_change(move|s:&mut State,inside,_|{if inside{s.finder.selected=index;}})
            .child(row().gap(7.0).center_y().child(shell::icon(s, "Hash", 13.0, t.subtle)).child(text(project).font(font(11.0)).color(t.muted).grow(1.0).min_w(0.0).wrap()))
            .child(text(title).font(TextStyle::new(15.0, 500.0).lh(23.25)).color(t.text).w_full().wrap());
        if history { card = card.child(text(excerpt).font(font(13.0)).color(t.muted).w_full().wrap()); }
        results = results.child(card.on_press(move |s: &mut State, tx: &mut Tx| finder::open(s, index, tx)));
    }
    body = body.child(results);
    if rows.is_empty() {
        use crate::ui::recovery::{illustration, Scene};
        let mark = if history && (s.search.loading || s.search.data.as_ref().is_some_and(|d| d.indexing)) {
            shell::icon(s, "SearchCode", 28.0, t.subtle)
        } else {
            illustration(s, if history && s.search.error.is_some() { Scene::LostSignal } else { Scene::LostThread }, 240.0)
        };
        body = body.child(col().key("finder-empty").w_full().min_h(220.0).center().gap(12.0)
            .child(mark)
            .child(text(if history && s.search.loading { "Searching…" } else if s.search.error.is_some() && history { "Search is temporarily unavailable" } else { "No matching conversations" }).font(TextStyle::new(16.0, 500.0)).color(t.text).w_full().wrap())
            .child(text(if history { "Search published text, or switch to Threads to find a title." } else { "Try another title or project name, or search Published messages." }).font(font(12.0)).color(t.muted).w_full().wrap()));
    }
    col().key("search-workspace").role("region").label("Search conversations").w_full().h_full().radius(14.0).clip_rounded(14.0).fill(t.surface).border(1.0, t.rule)
        .instant_changes().instant_entrances().transition(rune::Transition::none())
        .child(row().w_full().px(24.0).py(16.0).gap(12.0).center_y().border_sides([0.0, 0.0, 1.0, 0.0], t.rule)
            .child(tool(s, "search-navigate-back", "Back · Alt+Left", "ArrowLeft", |s, tx| crate::route_history::go(s, false, tx)).disabled(!s.routes.can_back()))
            .child(tool(s, "search-navigate-forward", "Forward · Alt+Right", "ArrowRight", |s, tx| crate::route_history::go(s, true, tx)).disabled(!s.routes.can_forward()))
            .child(text("Search").font(TextStyle::new(18.0, 600.0)).color(t.text).grow(1.0))
            .child(tool(s, "search-close", "Close search · Escape", "X", finder::close)))
        .child(col().w_full().px(28.0).py(22.0).gap(16.0).items_center()
            .child(col().w_full().max_w(960.0).gap(16.0).child(tabs).child(query)
                .child(text(count).key("finder-count").role("status").font(font(11.0)).color(t.muted).w_full().wrap())))
        .child(col().key("search-results-scroll").w_full().grow(1.0).min_h(0.0).px(28.0).pb(24.0).items_center().scroll(ScrollSpec::default()).child(body))
        .child(keyboard_hints(s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime, TextEdit};
    const A: &str = "100000000000000001";
    const B: &str = "100000000000000002";
    fn runtime(hidden: bool, detached: bool) -> Runtime<State> {
        let mut s = crate::initial(); s.demo = false; s.port = 0; s.replay_mode = false; s.detached = detached;
        s.composer = crate::composer::Composer::new(true); s.draft_store = crate::draft_store::Store::new(true);
        s.preferences.sidebar_hidden = hidden; s.thread = Some(A.into()); s.title = "Original conversation".into();
        s.composer.drafts.insert(A.into(), crate::composer::Draft { text: TextEdit::new("Keep my unsent café draft"), ..Default::default() });
        s.projects = vec![crate::client::Project { id: "100000000000000010".into(), name: "Fixture".into(), sessions: [A, B].into_iter().enumerate().map(|(i, id)| crate::client::Session {
            id: format!("session-{i}"), title: if i == 0 { "Original conversation" } else { "Second conversation" }.into(), thread_id: Some(id.into()), guild_id: None,
            status: "idle".into(), updated_at: i as u64, response_at: None, agent_count: 0,
        }).collect() }];
        s.finder.reindex(&s.projects); s.finder.active = true;
        let mut rt = Runtime::new(s, crate::ui::view, (1440.0, 940.0), Env::new(true, 1.0)); rt.set_system_reduced_motion(true); rt.frame(0.0); rt
    }
    fn click(rt: &mut Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}")); rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(0.016);
    }
    #[test] fn results_use_the_document_width_without_replacing_project_navigation() {
        let rt = runtime(false, false);
        let workspace = rt.presented("search-workspace").unwrap().0;
        assert_eq!(workspace[0], 530.0); assert!(workspace[2] > 850.0);
        assert!(rt.presented("thread-search").unwrap().0[2] > 750.0);
        assert!(rt.find("collapse-Fixture").is_some());
        assert!(rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|key| key.starts_with("finder-hit-"))).all(|e| !e.path.contains("thread-sidebar")));
        let composer = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(&format!("composer-{A}"))).unwrap();
        assert!(composer.inert); assert_eq!(rt.state.composer.drafts[A].text.text, "Keep my unsent café draft");
    }
    #[test] fn close_restores_the_existing_draft_without_expanding_a_hidden_sidebar() {
        let mut rt = runtime(true, false); assert!(rt.state.preferences.sidebar_hidden);
        click(&mut rt, "search-close");
        assert!(!rt.state.finder.active); assert!(rt.state.preferences.sidebar_hidden);
        assert_eq!(rt.state.thread.as_deref(), Some(A)); assert_eq!(rt.state.composer.drafts[A].text.text, "Keep my unsent café draft");
        assert!(rt.find(&format!("composer-{A}")).is_some()); assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn selecting_a_result_replaces_search_with_the_conversation_and_keeps_old_draft() {
        let mut rt = runtime(false, false); click(&mut rt, "finder-hit-0");
        assert_eq!(rt.state.thread.as_deref(), Some(B)); assert!(!rt.state.finder.active);
        assert_eq!(rt.state.composer.drafts[A].text.text, "Keep my unsent café draft");
        assert!(rt.find("search-workspace").is_none()); assert!(rt.state.routes.can_back());
    }
    #[test] fn detached_search_uses_the_whole_document_and_scope_switch_is_local() {
        let mut rt = runtime(true, true);
        assert_eq!(rt.presented("search-workspace").unwrap().0[0], 12.0);
        assert!(rt.find("thread-sidebar").is_none());
        click(&mut rt, "search-scope-messages"); assert!(rt.state.finder.mode == Mode::History); assert!(rt.state.search.loading);
        assert_eq!(rt.state.thread.as_deref(), Some(A));
        click(&mut rt, "search-scope-threads"); assert!(rt.state.finder.mode == Mode::Titles);
        assert_eq!(rt.state.composer.drafts[A].text.text, "Keep my unsent café draft");
    }
    fn key(rt:&mut Runtime<State>,key:rune::Key,cmd:bool,shift:bool){
        rt.key(rune::KeyEvent{key,mods:rune::Mods{cmd,shift,..Default::default()}});rt.frame(0.0);
    }
    fn focused(rt: &Runtime<State>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref()==Some(key) && e.focused && !e.inert)
    }
    #[test] fn ime_candidate_navigation_keeps_search_scope_and_selection() {
        let mut rt = runtime(false, false);
        rt.on_key = Some(crate::shell::input_key);
        rt.update(|_, tx| tx.focus("thread-search", true));
        rt.frame(0.0);
        assert!(rt.state.finder.hits.len() > 1);
        rt.ime(rune::Ime::Preedit("ni".into(), Some((0, 2)), vec![]));
        rt.frame(0.0);
        key(&mut rt, rune::Key::Down, false, false);
        key(&mut rt, rune::Key::Command('k'), true, true);
        key(&mut rt, rune::Key::Enter, false, false);
        assert!(rt.state.finder.active && rt.state.finder.mode == Mode::Titles);
        assert_eq!(rt.state.finder.selected, 0);
        rt.ime(rune::Ime::Commit("你".into()));
        rt.frame(0.0);
        assert_eq!(rt.state.finder.query.text, "你");
        key(&mut rt, rune::Key::Command('k'), true, false);
        assert!(rt.state.finder.mode == Mode::History);
    }
    #[test]fn drawer_search_shortcuts_return_to_a_visible_opener_after_resize(){
        for (shortcut,shift) in [(rune::Key::Command('k'),false),(rune::Key::Command('k'),true),(rune::Key::Tab,false)] {
            let mut rt=runtime(false,false);rt.on_key=Some(crate::shell::input_key);
            click(&mut rt,"search-close");
            rt.set_viewport((960.0,800.0),1.0);for _ in 0..3{rt.frame(0.016);}
            rt.update(crate::responsive::toggle);rt.frame(0.016);
            assert!(focused(&rt,"sidebar-search"));
            key(&mut rt,shortcut,true,shift);
            assert!(focused(&rt,"thread-search") && !rt.state.responsive.drawer);
            assert_eq!(rt.state.finder.mode==Mode::History,shift);
            rt.set_viewport((480.0,800.0),1.0);for _ in 0..3{rt.frame(0.016);}
            key(&mut rt,rune::Key::Escape,false,false);
            assert!(focused(&rt,"workspace-menu"));
            assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test]fn switching_windows_cancels_partial_chords_and_preserves_draft_focus(){
        for detached in [false,true] {
            let mut rt=runtime(true,detached);rt.on_key=Some(crate::shell::input_key);
            click(&mut rt,"search-close");
            key(&mut rt,rune::Key::Command('p'),true,false);
            assert!(rt.state.composer.editor_prefix.is_some());
            rt.update(|s,tx|crate::window_focus(s,false,tx));rt.frame(0.0);
            rt.update(|s,tx|crate::window_focus(s,true,tx));rt.frame(0.0);
            key(&mut rt,rune::Key::Text("p".into()),false,false);
            assert!(!rt.state.composer.expanded);
            assert_eq!(rt.state.composer.drafts[A].text.text,"Keep my unsent café draftp");
            rt.update(|_,tx|tx.blur());rt.frame(0.0);
            key(&mut rt,rune::Key::Text(" ".into()),false,false);
            rt.update(|s,tx|crate::window_focus(s,false,tx));rt.frame(0.0);
            rt.update(|s,tx|crate::window_focus(s,true,tx));rt.frame(0.0);
            key(&mut rt,rune::Key::Text(" ".into()),false,false);
            assert!(!rt.state.finder.active && rt.state.composer.outgoing.is_empty());
        }
    }
    #[test]fn ctrl_k_cycles_session_titles_and_published_history_from_the_composer(){
        let mut rt=runtime(true,false);rt.on_key=Some(crate::shell::input_key);click(&mut rt,"search-close");
        key(&mut rt,rune::Key::Command('k'),true,false);assert!(rt.state.finder.active&&rt.state.finder.mode==Mode::Titles);
        key(&mut rt,rune::Key::Text("café".into()),false,false);assert_eq!(rt.state.finder.query.text,"café");
        key(&mut rt,rune::Key::Command('k'),true,false);assert!(rt.state.finder.mode==Mode::History);assert!(rt.state.finder.query.text.is_empty());
        key(&mut rt,rune::Key::Command('k'),true,false);assert!(rt.state.finder.mode==Mode::Titles);
        key(&mut rt,rune::Key::Command('k'),true,true);assert!(rt.state.finder.mode==Mode::History);
        key(&mut rt,rune::Key::Tab,true,false);assert!(rt.state.finder.mode==Mode::Titles);
        key(&mut rt,rune::Key::Escape,false,false);assert!(!rt.state.finder.active);
        assert_eq!(rt.state.composer.drafts[A].text.text,"Keep my unsent café draft");assert!(rt.state.preferences.sidebar_hidden);assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn double_space_is_background_only_and_resets_after_other_input(){
        let mut rt=runtime(false,false);rt.on_key=Some(crate::shell::input_key);click(&mut rt,"search-close");
        let original=rt.state.composer.drafts[A].text.text.clone();
        key(&mut rt,rune::Key::Text(" ".into()),false,false);key(&mut rt,rune::Key::Text(" ".into()),false,false);
        assert!(!rt.state.finder.active);assert_eq!(rt.state.composer.drafts[A].text.text,format!("{original}  "));
        rt.update(|_,tx|tx.blur());rt.frame(0.0);
        key(&mut rt,rune::Key::Text(" ".into()),false,false);assert!(!rt.state.finder.active);
        key(&mut rt,rune::Key::Text("x".into()),false,false);
        key(&mut rt,rune::Key::Text(" ".into()),false,false);assert!(!rt.state.finder.active);
        key(&mut rt,rune::Key::Text(" ".into()),false,false);assert!(rt.state.finder.active&&rt.state.finder.mode==Mode::Titles);
        assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn ctrl_tab_cycles_both_search_scopes_without_losing_query_or_draft(){
        let mut rt=runtime(true,false);rt.on_key=Some(crate::shell::input_key);
        click(&mut rt,"thread-search");
        key(&mut rt,rune::Key::Text("café".into()),false,false);
        for shift in [false,false,true,true] {
            let history=rt.state.finder.mode==Mode::Titles;
            key(&mut rt,rune::Key::Tab,true,shift);
            assert_eq!(rt.state.finder.mode==Mode::History,history);
            assert!(rt.state.finder.active);assert_eq!(rt.state.finder.query.text,"café");
            assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("thread-search")&&e.focused));
        }
        assert_eq!(rt.state.composer.drafts[A].text.text,"Keep my unsent café draft");
        assert!(rt.state.composer.outgoing.is_empty());assert!(rt.state.preferences.sidebar_hidden);
    }
    #[test]fn ctrl_tab_opens_titles_from_conversation_and_cycles_from_a_focused_tab(){
        let mut rt=runtime(false,false);rt.on_key=Some(crate::shell::input_key);click(&mut rt,"search-close");
        key(&mut rt,rune::Key::Tab,true,false);assert!(rt.state.finder.active&&rt.state.finder.mode==Mode::Titles);
        rt.update(|_,tx|tx.focus("search-scope-threads",true));rt.frame(0.0);
        key(&mut rt,rune::Key::Tab,true,false);assert!(rt.state.finder.mode==Mode::History);
        key(&mut rt,rune::Key::Tab,false,false);assert!(rt.state.finder.mode==Mode::History);
    }
    #[test]fn keyboard_hints_have_individual_electron_sized_caps(){
        let rt=runtime(false,false);
        for key in ["navigate","open","return","scope","tabs"] {
            let rect=rt.presented(&format!("search-keycap-{key}")).unwrap().0;
            assert_eq!(rect[3],20.0);assert!(rect[2]>=20.0);
        }
    }
    #[test]fn search_shortcuts_work_from_other_sections_but_not_over_modals(){
        let mut rt=runtime(false,false);rt.on_key=Some(crate::shell::input_key);click(&mut rt,"search-close");rt.state.proposals.visible=true;rt.frame(0.0);
        key(&mut rt,rune::Key::Command('k'),true,false);assert!(rt.state.finder.active);assert!(rt.state.proposals.visible);
        key(&mut rt,rune::Key::Escape,false,false);assert!(!rt.state.finder.active);
        rt.state.shell.popup=Some(crate::shell::Popup::Interface);rt.frame(0.0);
        key(&mut rt,rune::Key::Command('k'),true,false);assert!(!rt.state.finder.active);assert!(rt.state.shell.popup.is_some());
    }
}
