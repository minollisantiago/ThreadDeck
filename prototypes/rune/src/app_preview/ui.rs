use super::*;
use rune::{Anim,Beat,Color,Cx,El,Icon,Key,KeyEvent,ScrollSpec,Sequence,TextStyle,col,el,row,text,text_input};
fn font(size:f32,weight:f32)->TextStyle{TextStyle::new(size,weight).lh(size*1.55)}
fn icon(name:&str,size:f32,color:Color)->El{
    const SEARCH:Icon=Icon{name:"preview-search",view:24.0,body:r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></g>"#};
    const ARROW:Icon=Icon{name:"preview-signal",view:24.0,body:r#"<path fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" d="m8 4 8 8-8 8"/>"#};
    const ORBIT:Icon=Icon{name:"preview-orbit",view:24.0,body:r#"<path fill="none" stroke="currentColor" stroke-width=".3" d="M12 .5a11.5 11.5 0 0 1 11.5 11.5"/>"#};
    const TOP:Icon=Icon{name:"preview-layer-top",view:40.0,body:r#"<path transform="translate(4 0)" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" d="m16 8 12 6-12 6-12-6Z"/>"#};
    const MID:Icon=Icon{name:"preview-layer-mid",view:40.0,body:r#"<path transform="translate(4 0)" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" d="m4 21 12 6 12-6"/>"#};
    const BOTTOM:Icon=Icon{name:"preview-layer-bottom",view:40.0,body:r#"<path transform="translate(4 0)" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" d="m4 28 12 6 12-6"/>"#};
    rune::icon(match name{"Search"=>&SEARCH,"Arrow"=>&ARROW,"Orbit"=>&ORBIT,"Top"=>&TOP,"Mid"=>&MID,"Bottom"=>&BOTTOM,_=>unreachable!()},size).color(color).a11y_hidden()
}
fn button(s:&State,key:&str,label:&str,disabled:bool,callback:fn(&mut State,&mut Tx))->El{
    let t=s.preferences.theme();let motion=rune::Curve::tween(0.15,rune::Easing::cubic(0.4,0.0,0.2,1.0));
    el().key(key).role("button").label(label).focusable(true).h(36.0).px(12.0).center().radius(8.0).fill(t.row).hover_fill(t.hover).hover_motion(motion,motion).focus_ring(2.0,3.0,t.accent).disabled(disabled).opacity(if disabled{0.5}else{1.0})
        .child(text(label).font(TextStyle::new(12.0,500.0).lh(16.0)).color(t.text))
        .on_press(callback)
        .on_key(move|s:&mut State,event:&KeyEvent,tx:&mut Tx|{
            if !disabled && event.key==Key::Enter && event.mods==Default::default(){if !tx.key_repeat(){callback(s,tx);}true}else{false}
        })
}
pub(super) fn address(s:&mut State,tx:&mut Tx){
    s.input.set_selection(0,s.input.text.len());
    s.history_query.clear();s.selected=None;s.history_open=!s.history.entries.is_empty();
    tx.focus("preview-url",true);
}
fn shortcut(s:&mut State,event:&KeyEvent,tx:&mut Tx)->bool{
    if s.input.is_composing() || event.mods.alt {return false;}
    let plain=event.mods==Default::default();
    if event.is_command('l') && !event.mods.shift {
        if !tx.key_repeat(){address(s,tx);}return true;
    }
    if (event.key==Key::Function(12)&&plain) || (event.is_command('i')&&event.mods.shift) {
        if s.connected && !tx.key_repeat(){devtools(s,tx);}return true;
    }
    if (event.key==Key::Function(5)&&plain) || (event.is_command('r')&&!event.mods.shift) {
        if s.url.is_some() && !tx.key_repeat(){reload(s,tx);}return true;
    }
    #[cfg(windows)]
    if s.connected && let Some(browser)=&s.browser {
        let boundary=event.key==Key::Tab && !event.mods.cmd && !event.mods.ctrl &&
            matches!((tx.focused(),event.mods.shift),(Some("preview-phone"),false)|(Some("preview-url"),true));
        if boundary || (plain && event.key==Key::Function(6)) {
            if !tx.key_repeat() && browser.focus_page(event.mods.shift).is_ok(){tx.blur();s.history_open=false;s.selected=None;}
            return true;
        }
    }
    false
}
fn input_key(s:&mut State,event:&KeyEvent,tx:&mut Tx)->bool{
    if s.input.is_composing(){return false;}
    // Holding Enter after filling a suggestion must not submit the address.
    if tx.key_repeat() && event.key==Key::Enter{return true;}
    match event.key{
        Key::Down|Key::Up if !event.mods.cmd&&!event.mods.alt&&!event.mods.shift=>{
            if s.history.entries.is_empty(){return false;}
            if !s.history_open{s.history_query.clear();s.selected=None;}s.history_open=true;
            let count=s.matches().len();s.selected=if count==0{None}else{Some(match(s.selected,event.key==Key::Down){(None,true)=>0,(None,false)=>count-1,(Some(i),true)=>(i+1)%count,(Some(i),false)=>(i+count-1)%count})};
            if let Some(index)=s.selected{tx.scroll_into_view(format!("preview-history-{index}"));}true
        }
        Key::Enter if s.history_open&&s.selected.is_some()=>{select_history(s,s.selected.unwrap_or(0),tx);true}
        Key::Escape if s.history_open=>{s.history_open=false;s.selected=None;true}
        Key::Tab if s.history_open&&!event.mods.shift=>{tx.focus("preview-forget",true);true}
        _=>false
    }
}
fn history(s:&State,height:f32)->El{
    if !s.history_open{return el();}let t=s.preferences.theme();let matches=s.matches();
    let mut list=col().key("preview-history-list").role("listbox").label("Previously connected apps").w_full().padding(4.0).max_h((height-260.0).clamp(70.0,240.0)).scroll(ScrollSpec::default());
    for(index,entry)in matches.iter().enumerate(){
        let selected=s.selected==Some(index);let port=url::Url::parse(&entry.url).ok().and_then(|url|url.port_or_known_default()).unwrap_or(80);
        let mut option=col().key(format!("preview-history-{index}")).role("option").label(format!("{} — {}",entry.name,entry.url)).a11y_selected(selected).w_full().padding(10.0).gap(2.0).radius(5.0)
            .fill(if selected{crate::appearance::mix(t.accent,t.surface,0.07)}else{Color::TRANSPARENT}).hover_fill(crate::appearance::mix(t.accent,t.surface,0.07)).hover_motion(Anim::INSTANT,Anim::INSTANT).preserve_focus_on_press(true)
            .child(row().w_full().gap(14.0).center_y().child(text(&entry.name).font(font(11.0,400.0)).color(t.text).grow(1.0).min_w(0.0).truncate())
                .child(text(format!(":{port}")).font(font(10.0,400.0)).color(t.ink)))
            .child(text(&entry.url).font(font(9.0,400.0)).color(t.muted).w_full().truncate());
        if selected{option=option.child(el().pin(Some(0.0),Some(8.0),None,Some(8.0)).w(2.0).fill(t.accent).a11y_hidden());}
        list=list.child(option.on_press(move|s:&mut State,tx:&mut Tx|select_history(s,index,tx)).role("option").focusable(false));
    }
    if matches.is_empty(){list=list.child(text("No matching apps.").font(font(10.0,400.0)).color(t.muted).px(9.0).py(8.0));}
    col().key("preview-history").w(s.history_width.max(240.0)).max_w(s.history_width.max(240.0)).mt(8.0).radius(9.0).fill(t.surface).border(1.0,t.rule)
        .child(text("RECENTLY CONNECTED").font(font(8.0,400.0).tracking(1.2)).color(t.subtle).pt(10.0).px(13.0).pb(6.0))
        .child(list).child(row().w_full().px(12.0).py(7.0).gap(12.0).center_y().flex_wrap().border_sides([1.0,0.0,0.0,0.0],t.rule)
            .child(text("↑ ↓ to choose · Enter to fill · Connect to open").font(font(8.0,400.0)).color(t.subtle).grow(1.0).min_w(0.0).wrap())
            .child(el().key("preview-forget").role("button").label("Forget all recent connections").focusable(true).padding(3.0).focus_ring(2.0,3.0,t.accent).hover_group()
                .child(text("Forget all").font(font(9.0,400.0)).color(t.muted).group_color(t.text))
                .on_press(|s:&mut State,tx:&mut Tx|{s.history.clear();s.history_open=false;s.selected=None;tx.focus("preview-url",true);})
                .on_key(|s:&mut State,event,tx|{match event.key{
                    Key::Tab if event.mods.shift=>{tx.focus("preview-url",true);true},
                    Key::Tab=>{s.history_open=false;s.selected=None;tx.focus("preview-connect",true);true},
                    Key::Enter if event.mods==Default::default()=>{if !tx.key_repeat(){s.history.clear();s.history_open=false;s.selected=None;tx.focus("preview-url",true);}true},
                    _=>false,
                }})))
}
const SIGNAL:&[Beat]=&[Beat::new(0.0).opacity(0.12),Beat::new(0.192).opacity(0.12).easing(rune::Easing::LINEAR),Beat::new(0.48).opacity(1.0).easing(rune::Easing::LINEAR),Beat::new(0.672).opacity(1.0).easing(rune::Easing::LINEAR),Beat::new(1.04).opacity(0.12).easing(rune::Easing::LINEAR),Beat::new(1.6).opacity(0.12).easing(rune::Easing::LINEAR)];
const ORBIT:&[Beat]=&[Beat::new(0.0),Beat::new(3.0).rotate(std::f32::consts::TAU).easing(rune::Easing::LINEAR)];
const REVERSE:&[Beat]=&[Beat::new(0.0),Beat::new(4.0).rotate(-std::f32::consts::TAU).easing(rune::Easing::LINEAR)];
const INNER:&[Beat]=&[Beat::new(0.0),Beat::new(4.3).rotate(-std::f32::consts::TAU).easing(rune::Easing::LINEAR)];
const LAYER_TOP:&[Beat]=&[Beat::new(0.0).translate(0.0,-4.0).opacity(0.45),Beat::new(1.12),Beat::new(1.82),Beat::new(2.8).translate(0.0,-4.0).opacity(0.45)];
const LAYER_MID:&[Beat]=&[Beat::new(0.0).opacity(0.45),Beat::new(1.12),Beat::new(1.82),Beat::new(2.8).opacity(0.45)];
const LAYER_BOTTOM:&[Beat]=&[Beat::new(0.0).translate(0.0,4.0).opacity(0.45),Beat::new(1.12),Beat::new(1.82),Beat::new(2.8).translate(0.0,4.0).opacity(0.45)];
fn loading(s:&State,reduced:bool)->El{
    let t=s.preferences.theme();let mut relay=el().key("preview-loading-relay").size(340.0,180.0).a11y_hidden();
    for(index,(x,label))in[(24.0,"DEV SERVER"),(250.0,"PREVIEW")].into_iter().enumerate(){
        let mut orbit=el().size(90.0,90.0).absolute(x-12.0,45.0).radius(45.0).border(1.0,t.accent.alpha(0.08)).child(icon("Orbit",90.0,t.accent));
        if !reduced{orbit=orbit.sequence(Sequence::new(if index==0{REVERSE}else{ORBIT}).repeating());}
        let mut destination=el().size(36.0,36.0);
        for(i,(glyph,frames))in[("Top",LAYER_TOP),("Mid",LAYER_MID),("Bottom",LAYER_BOTTOM)].into_iter().enumerate(){let mut layer=icon(glyph,36.0,t.accent).absolute(0.0,0.0);if !reduced{layer=layer.sequence(Sequence::new(frames).delay(i as f64*0.14).repeating());}destination=destination.child(layer);}
        if index==1{let mut inner=el().absolute(x-5.0,52.0).size(76.0,76.0).radius(38.0).border(1.0,t.accent.alpha(0.08)).child(icon("Orbit",76.0,t.accent));if !reduced{inner=inner.sequence(Sequence::new(INNER).repeating());}relay=relay.child(inner);}
        relay=relay.child(orbit).child(el().absolute(x,57.0).size(66.0,66.0).center().radius(33.0).border(1.0,t.accent.alpha(0.21)).fill(crate::appearance::mix(t.accent,t.ground,0.03))
            .child(if index==0{text(">_").font(font(20.0,400.0).tracking(-2.0)).color(t.muted)}else{destination}))
            .child(text(label).font(font(8.0,400.0).tracking(1.0)).color(t.subtle).absolute(if index==0{4.0}else{230.0},143.0).w(106.0).center());
    }
    let mut arrows=row().absolute(108.0,78.0).size(124.0,24.0).gap(5.0).center_y();
    for i in 0..5{let mut arrow=icon("Arrow",12.0,t.accent).opacity(if reduced{0.5}else{0.12});if !reduced{arrow=arrow.sequence(Sequence::new(SIGNAL).delay(i as f64*0.16).repeating());}arrows=arrows.child(arrow);}
    let mut dots=row().gap(3.0).a11y_hidden();for i in 0..3{let mut dot=el().size(3.0,3.0).fill(t.accent).opacity(if reduced{0.6}else{0.12});if !reduced{dot=dot.sequence(Sequence::new(SIGNAL).delay(i as f64*0.16).repeating());}dots=dots.child(dot);}
    col().items_center().max_w(440.0).child(relay.child(arrows))
        .child(row().role("status").label("Connecting").gap(5.0).center_y().mt(10.0).child(text("Connecting").font(font(12.0,400.0)).color(t.text)).child(dots))
        .child(text(s.url.as_ref().map(|url|url[url::Position::BeforeHost..url::Position::AfterPort].to_owned()).unwrap_or_default()).font(font(10.0,400.0)).color(t.muted).mt(4.0).w_full().wrap())
}
pub fn view(s:&State,cx:&mut Cx<State>)->El{
    cx.press_cursor(rune::Cursor::Pointer);
    let t=s.preferences.theme();cx.caption_color(t.muted);let insets=cx.chrome_insets();
    let titlebar=row().key("preview-titlebar").role("region").label("Local app preview window title bar").w_full().h(if cx.is_full_screen(){0.0}else{38.0}).pl(14.0+insets.leading).pr(insets.trailing).gap(8.0).center_y().window_drag()
        .child(s.hush.as_ref().map_or_else(el, |h| el().pixels(h.brand.pixels())).size(14.0,14.0).a11y_hidden()).child(text("ThreadDeck Rust").font(font(10.0,400.0)).color(t.muted))
        .child(text("APP PREVIEW").font(font(8.0,400.0).tracking(1.0)).color(t.subtle).pl(4.0));
    let input=text_input(&s.input,font(11.0,400.0)).key("preview-url").label("Local app port or URL").role("combobox").single_line().expanded(s.history_open).controls("preview-history-list")
        .active_descendant(s.selected.filter(|_|s.history_open).map(|index|format!("preview-history-{index}")).unwrap_or_default())
        .placeholder("5173 or http://localhost:3000/path",t.muted).w_full().h(40.0).pl(38.0).pr(35.0).py(8.0).radius(8.0).fill(t.surface).color(t.text)
        .border(1.0,if s.preferences.mode==crate::appearance::Mode::Dark&&s.preferences.dark==crate::appearance::Dark::Original{t.rule}else{Color::TRANSPARENT}).focus_ring(1.0,-1.0,crate::appearance::mix(t.accent,t.surface,0.28))
        .on_edit(|s:&mut State|&mut s.input).on_input_change(|s:&mut State,_:&mut Tx|{s.history_query=s.input.text.clone();s.selected=None;s.history_open=!s.history.entries.is_empty();})
        .on_focus_change(|s:&mut State,focused,tx|{if focused{s.history_query.clear();s.selected=None;s.history_open=!s.history.entries.is_empty();}else if tx.focused()!=Some("preview-forget"){s.history_open=false;}})
        .on_input_key(input_key).on_submit(connect);
    let search=el().grow(1.0).min_w(240.0).h(40.0).on_layout(|s:&mut State,[_,_,w,_]|s.history_width=w)
        .child(input).child(icon("Search",15.0,t.subtle).absolute(13.0,13.0));
    let phone=row().key("preview-phone").role("checkbox").label("390px viewport").help("Preview at phone width").checked(s.phone).focusable(true).pl(8.0).pr(4.0).gap(7.0).center_y().focus_ring(2.0,3.0,t.accent)
        .child(el().size(13.0,13.0).radius(2.0).border(1.0,t.subtle).fill(if s.phone{t.accent}else{t.surface})
            .child(if s.phone{text("✓").font(font(10.0,600.0)).color(t.ground)}else{el()}))
        .child(text("390px viewport").font(font(10.0,400.0)).color(t.muted)).on_press(|s:&mut State|s.phone=!s.phone);
    let mut toolbar=col().key("preview-toolbar").w_full().px(20.0).pt(16.0).pb(17.0).border_sides([0.0,0.0,1.0,0.0],t.rule)
        .child(row().w_full().gap(8.0).flex_wrap().center_y().child(search)
            .child(button(s,"preview-connect","Connect",false,connect)).child(button(s,"preview-reload","Reload",s.url.is_none(),reload))
            .child(button(s,"preview-devtools","DevTools",!s.connected,devtools)).child(phone)).child(history(s,cx.window_size().1));
    if let Some(warning)=&s.history.warning{toolbar=toolbar.child(text(warning).role("status").font(font(10.0,400.0)).color(t.warning).mt(10.0).w_full().wrap());}
    if s.connected{toolbar=toolbar.child(text(&s.status).role("status").font(font(10.0,400.0)).color(t.muted).mt(10.0).w_full().wrap());}
    // Attach the empty host for initial creation, then hide the native HWND while
    // loading so it cannot cover Rune's loader. Hiding retains its window parent.
    let slot=el().key("preview-browser").role("webview").label("Local app content").w(if s.phone{390.0}else{cx.window_size().0}).h_full().frame_motion(Anim::INSTANT)
        .opacity(if s.connected||s.pending{1.0}else{0.0}).opacity_motion(Anim::INSTANT).native_view(&s.slot)
        .on_layout_tx(|s:&mut State,[_,_,w,h],tx|{if s.bounds!=(w,h){s.bounds=(w,h);tx.request_poll();}});
    let mut body=col().key("preview-body").w_full().grow(1.0).min_h(0.0).items_center().child(if s.connected{slot}else{slot.inert()});
    if !s.connected{
        let empty=if s.loading{loading(s,cx.is_reduced_motion())}else{
            let (width,height)=cx.window_size();
            let scale=if height<=460.0{1.0}else if height<=600.0||width<528.0{2.0}else{3.0};
            let mut art=el().key("preview-hush").size(160.0*scale,96.0*scale).mb(12.0).a11y_hidden();
            if let Some(hush)=&s.hush {
                let image=if cx.is_reduced_motion(){&hush.still}else{&hush.animated};
                art=art.pixels(image.pixels()).image_filter(rune::ImageFilter::Nearest);
            }
            col().w_full().max_w(480.0).items_center().child(art)
                .child(text("LOCAL DEVELOPMENT").font(font(9.0,400.0).tracking(1.8)).color(t.subtle))
                .child(text(&s.status).key("preview-status").role("status").font(TextStyle::new(12.0,400.0).lh(22.8)).color(t.muted).w_full().max_w(440.0).wrap().center())
        };
        body=body.child(el().absolute(0.0,0.0).w_full().h_full().px(24.0).py(32.0).center().scroll(ScrollSpec::default()).child(empty));
    }
    let root=col().key("local-app-preview").on_key_preview(shortcut).w_full().h_full().fill(t.ground).child(titlebar).child(toolbar).child(body);
    // This companion is a standalone crate, without the main window's chrome module.
    #[cfg(windows)]
    if !cx.is_full_screen() && !cx.is_maximized() {
        let color = cx.system_contrast().map_or(t.rule, |theme| theme.text);
        return root.child(rune::rule(0.5, color).absolute(0.0, 0.0).w_full().a11y_hidden());
    }
    root
}

#[cfg(test)]mod tests{
    use super::*;
    fn runtime()->rune::Runtime<State>{let mut rt=rune::Runtime::new(State::new(model::Configuration{dashboard_port:4444,theme:Default::default(),scene:Default::default()},None),view,(1100.0,850.0),rune::Env::new(true,1.0));rt.frame(0.0);rt}
    fn click(rt:&mut rune::Runtime<State>,key:&str){let(x,y)=rt.find(key).unwrap();rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);}
    #[test]
    fn address_shortcut_and_keyboard_history_require_explicit_connect(){
        let mut rt=runtime();
        rt.state.history.remember("3001","Other app");
        rt.state.input.replace_text("unfinished address");
        click(&mut rt,"preview-phone");
        rt.key(KeyEvent{key:Key::Command('l'),mods:rune::Mods{cmd:true,..Default::default()}});
        rt.frame(0.0);
        assert!(rt.state.history_open);
        assert_eq!(rt.state.input.text,"unfinished address");
        rt.key(Key::Down.into());rt.frame(0.0);
        rt.key(Key::Enter.into());rt.frame(0.0);
        assert_eq!(rt.state.input.text,"http://127.0.0.1:3001/");
        assert!(!rt.state.history_open && rt.state.url.is_none());
        rt.key(Key::Tab.into());rt.frame(0.0);
        rt.key(Key::Enter.into());rt.frame(0.0);
        assert!(rt.state.loading && rt.state.pending);
        assert_eq!(rt.state.generation,1);
    }
    #[test]fn initial_toolbar_matches_source_geometry_without_connecting(){let rt=runtime();assert_eq!(rt.presented("preview-titlebar").unwrap().0[3],38.0);assert_eq!(rt.presented("preview-toolbar").unwrap().0[3],73.0);assert_eq!(rt.presented("preview-body").unwrap().0,[0.0,111.0,1100.0,739.0]);assert!(rt.state.url.is_none());assert!(!rt.state.pending);assert_eq!(&rt.presented("preview-hush").unwrap().0[2..],&[480.0,288.0]);}
    #[test]fn recent_selection_only_fills_and_explicit_connect_owns_loading(){let mut rt=runtime();rt.state.history.remember("3000","Fixture app");rt.state.history_open=true;rt.frame(0.0);click(&mut rt,"preview-history-0");assert_eq!(rt.state.input.text,"http://127.0.0.1:3000/");assert!(rt.state.url.is_none());assert!(!rt.state.pending);click(&mut rt,"preview-connect");assert!(rt.state.loading&&rt.state.pending);assert!(rt.state.history.entries.len()==1);}
    #[test]fn phone_viewport_is_exactly_390_and_errors_never_remember_failures(){let mut rt=runtime();click(&mut rt,"preview-phone");assert!(rt.state.phone,"phone {:?}, body {:?}",rt.presented("preview-phone"),rt.presented("preview-body"));assert_eq!(rt.presented("preview-browser").unwrap().0[2],390.0);rt.state.input.replace_text("4444");click(&mut rt,"preview-connect");assert!(!rt.state.loading);assert!(rt.state.history.entries.is_empty());}
}
