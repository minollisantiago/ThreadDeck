//! Electron's narrow workspace drawer. Width/mode are transient; never overwrite
//! the saved desktop sidebar width or visibility when crossing the breakpoint.
use crate::State;
use rune::{El,Key,KeyEvent,Tx,col,el};
pub const DRAWER_BELOW:f32=1434.0; // ceil(430 / .3), src/chat/workspace.tsx
pub struct Layout{pub width:f32,pub height:f32,pub drawer:bool}
impl Default for Layout{fn default()->Self{Self{width:1440.0,height:940.0,drawer:false}}}
pub fn narrow(s:&State)->bool{!s.detached&&s.responsive.width<DRAWER_BELOW}
pub fn small(s:&State)->bool{s.responsive.width<=600.0}
fn has_document(s:&State)->bool{s.thread.is_some()||s.project_draft.is_some()||s.finder.active||s.schedules.visible||s.proposals.visible||s.plugins.visible||s.moonlight.is_some()||s.catch_up.tab_open}
pub fn is_open(s:&State)->bool{narrow(s)&&(s.responsive.drawer||!has_document(s))}
pub fn observe(s:&mut State,[_,_,w,h]:[f32;4],tx:&mut Tx){
    let before=narrow(s);if s.responsive.width==w&&s.responsive.height==h{return;}
    s.responsive.width=w;s.responsive.height=h;
    if before!=narrow(s){s.responsive.drawer=false;}
    tx.request_poll();
}
pub fn close(s:&mut State,tx:&mut Tx){s.responsive.drawer=false;if has_document(s){tx.focus("sidebar-toggle",true);}}
pub fn toggle(s:&mut State,tx:&mut Tx){
    if narrow(s){s.responsive.drawer=!is_open(s);if s.responsive.drawer{tx.focus("sidebar-search",true);}else{tx.focus("sidebar-toggle",true);}}
    else{s.preferences.sidebar_hidden=!s.preferences.sidebar_hidden;s.save_preferences();}
}
pub fn reveal(s:&mut State,tx:&mut Tx){if narrow(s){s.responsive.drawer=true;tx.focus("sidebar-search",true);}}
pub fn input_key(s:&mut State,e:&KeyEvent,tx:&mut Tx)->bool{
    if !is_open(s){return false;}
    if e.key==Key::Escape{close(s,tx);return true;}
    if e.mods.cmd&&!e.mods.alt&&(matches!(e.key,Key::Command('k'))||matches!(&e.key,Key::Text(k)if k.eq_ignore_ascii_case("k"))){s.responsive.drawer=false;crate::finder::activate(s,tx);return true;}
    // Never forward a hidden composer's Send/Queue or editor chord through a drawer.
    e.mods.cmd||e.mods.alt
}
pub fn drawer(s:&State,size:(f32,f32),browser:El)->El{
    if !is_open(s){return el();}
    let t=s.preferences.theme();let width=if size.0<=380.0{size.0}else{430.0f32.min(size.0*0.96)};
    el().key("sidebar-drawer").role("dialog").label("Session manager").absolute(0.0,0.0).w_full().h_full()
        .transition(rune::Transition::opacity()).transition_motion(rune::Curve::tween(0.3,rune::Easing::cubic(0.25,0.1,0.25,1.0)),rune::Curve::tween(0.3,rune::Easing::cubic(0.25,0.1,0.25,1.0)))
        .fill(rune::Color::BLACK.alpha(8.0/15.0)).focus_return("sidebar-toggle").modal_tx(true,close)
        .on_key_preview(input_key)
        .child(col().key("sidebar-drawer-panel").absolute(0.0,0.0).w(width).h_full().padding(12.0).fill(t.ground)
            .transition(rune::Transition::offset(-width,0.0)).transition_motion(rune::Curve::tween(0.3,rune::Easing::cubic(0.25,0.1,0.25,1.0)),rune::Curve::tween(0.3,rune::Easing::cubic(0.25,0.1,0.25,1.0)))
            .child(browser.w_full().h_full()))
}

#[cfg(test)]mod tests{
    use super::*;
    fn runtime(width:f32)->rune::Runtime<State>{
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;s.thread=Some("1580548865910898688".into());s.preferences.sidebar_hidden=false;s.preferences.sidebar_width=Some(510.0);
        let mut rt=rune::Runtime::new(s,crate::ui::view,(width,760.0),rune::Env::new(true,1.0));rt.set_system_reduced_motion(true);for _ in 0..3{rt.frame(0.016);}rt
    }
    #[test]fn narrow_sidebar_is_modal_instead_of_consuming_document_width(){
        let mut rt=runtime(600.0);assert!(rt.find("sidebar-resizer").is_none());
        let pane=rt.presented("conversation-pane").unwrap().0;assert!(pane[2]>490.0,"{pane:?}");
        rt.update(toggle);rt.frame(0.016);assert!(rt.find("sidebar-drawer").is_some());
        let panel=rt.presented("sidebar-drawer-panel").unwrap().0;assert_eq!(panel[2],430.0);
        rt.key(Key::Escape.into());rt.frame(0.016);assert!(!rt.state.responsive.drawer);assert_eq!(rt.state.preferences.sidebar_width,Some(510.0));assert!(!rt.state.preferences.sidebar_hidden);
    }
    #[test]fn resize_and_drawer_shortcuts_do_not_send_or_change_desktop_preferences(){
        let mut rt=runtime(600.0);rt.update(toggle);rt.frame(0.016);
        rt.key(KeyEvent{key:Key::Enter,mods:rune::Mods{cmd:true,..Default::default()}});rt.frame(0.016);assert!(rt.state.composer.outgoing.is_empty());
        rt.set_viewport((1920.0,940.0),1.0);for _ in 0..3{rt.frame(0.016);}assert!(rt.find("sidebar-drawer").is_none());assert!(!rt.state.responsive.drawer);
        assert!(rt.find("sidebar-resizer").is_some());assert_eq!(rt.state.preferences.sidebar_width,Some(510.0));
    }
}
