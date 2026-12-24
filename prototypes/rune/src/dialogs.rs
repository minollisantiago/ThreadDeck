//! Measured Electron dialog primitives. No backend actions or retry policy here.
use crate::{State, appearance};
use rune::{Anim,El,Icon,ScrollSpec,TextStyle,Tx,col,el,row,text};
pub fn font(size:f32)->TextStyle{TextStyle::new(size,400.0).lh(size*1.55)}
pub fn glyph(name:&str,size:f32,color:rune::Color)->El{
    macro_rules! icon{($name:literal)=>{&Icon{name:concat!("dialog-",$name),view:24.0,body:include_str!(concat!("../assets/dialogs/",$name,".svg"))}};}
    let icon=match name{"Folder"=>icon!("Folder"),"GitBranch"=>icon!("GitBranch"),"Search"=>icon!("Search"),"RefreshCw"=>icon!("RefreshCw"),"Plus"=>icon!("Plus"),_=>icon!("X")};
    rune::icon(icon,size).color(color).a11y_hidden()
}
pub fn frame(s:&State,key:&str,width:f32)->El{
    let t=s.preferences.theme();col().key(key).w_full().max_w(width).min_h(0.0).radius(12.0).clip_rounded(12.0).fill(t.surface).border(1.0,t.rule)
        .shadow(24.0,100.0,rune::Color::BLACK.alpha(0.4)).frame_motion(Anim::INSTANT)
}
pub fn overlay(key:&str,label:&str,trigger:impl Into<String>,close:impl Fn(&mut State,&mut Tx)+'static)->El{
    el().key(key).role("dialog").label(label).absolute(0.0,0.0).w_full().h_full().padding(16.0).center().fill(appearance::hex("#000000").alpha(8.0/15.0))
        .focus_return(trigger).modal_tx(true,close)
}
pub fn top(key:&str,label:&str,trigger:impl Into<String>,viewport:(f32,f32),close:impl Fn(&mut State,&mut Tx)+'static)->El{
    col().key(key).role("dialog").label(label).absolute(0.0,0.0).w_full().h_full().px(12.0).pt(viewport.1*0.08).items_center().backdrop_blur(4.0).fill(appearance::hex("#000000").alpha(8.0/15.0))
        .focus_return(trigger).modal_tx(true,close)
}
pub fn action(s:&State,key:&str,label:&str,primary:bool,danger:bool,callback:impl Fn(&mut State,&mut Tx)+'static)->El{
    let t=s.preferences.theme();press(el().key(key).role("button").label(label).focusable(true).min_h(36.0).px(12.0).radius(8.0).center()
        .fill(if danger{appearance::mix(t.danger,t.surface,0.12)}else if primary{t.row}else{rune::Color::TRANSPARENT})
        .hover_fill(if primary{t.hover}else{t.row}).hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,2.0,t.ink)
        .child(text(label).font(font(15.0)).color(if danger{t.danger}else if primary{t.text}else{t.muted})),callback)
}
pub fn press(element:El,callback:impl Fn(&mut State,&mut Tx)+'static)->El{
    let callback=std::rc::Rc::new(callback);let enter=callback.clone();
    element.on_press(move|s:&mut State,tx:&mut Tx|callback(s,tx)).on_key(move|s:&mut State,event:&rune::KeyEvent,tx:&mut Tx|{
        if event.key==rune::Key::Enter&&event.mods==rune::Mods::default(){if !tx.key_repeat(){enter(s,tx);}true}else{false}
    })
}
pub fn close_button(s:&State,key:&str,label:&str,close:impl Fn(&mut State,&mut Tx)+'static)->El{
    let t=s.preferences.theme();press(el().key(key).role("button").label(label).help(label).focusable(true).size(24.0,24.0).radius(6.0).center().hover_fill(t.row)
        .focus_ring(2.0,2.0,t.ink).child(glyph("X",18.0,t.muted)),close)
}
pub fn hints(s:&State,creating:bool)->El{
    let t=s.preferences.theme();let mut footer=row().w_full().px(20.0).py(14.0).gap(16.0).center_y().flex_wrap().border_sides([1.0,0.0,0.0,0.0],t.rule);
    for(keys,label)in[("↑ ↓","navigate"),("Enter",if creating{"create"}else{"open"}),("Esc","exit")]{footer=footer.child(row().gap(6.0).center_y()
        .child(el().h(20.0).min_w(20.0).px(4.0).radius(4.0).border(1.0,t.rule).fill(t.hover).center().child(text(keys).font(TextStyle::new(12.0,500.0).lh(16.0).family(rune::Family::Named("Segoe UI, Roboto, Arial"))).color(t.muted)))
        .child(text(label).font(font(11.0)).color(t.subtle)));}footer
}
pub fn scroll_body(body:El,max_height:f32)->El{body.min_h(0.0).max_h(max_height.max(0.0)).scroll(ScrollSpec::default())}

#[cfg(test)]mod tests{
    #[test]fn stop_dialog_uses_compact_centered_frame_and_cancel_stays_safe(){
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;s.controls.stop_thread=Some("100000000000000001".into());
        let mut rt=rune::Runtime::new(s,crate::ui::view,(1440.0,940.0),rune::Env::new(true,1.0));rt.frame(0.0);
        let panel=rt.presented("stop-panel").unwrap().0;assert_eq!(panel[0],500.0);assert_eq!(panel[2],440.0);assert!((panel[1]+panel[3]/2.0-470.0).abs()<0.1);
        rt.update(|_,tx|tx.focus("cancel-stop",true));rt.frame(0.0);
        rt.key(rune::Key::Enter.into());rt.key_up(rune::Key::Enter.into());rt.frame(0.0);assert!(rt.state.controls.stop_thread.is_none());assert!(!rt.state.controls.stopping);assert!(rt.state.composer.outgoing.is_empty());
    }
}
