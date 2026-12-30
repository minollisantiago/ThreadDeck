//! Production composer control geometry. No submission/upload/recording policy here.
use crate::{State, appearance::{self,Mode}};
use rune::{Anim, El, Icon, Side, TextStyle, Tx, el, row, text};

pub fn symbol(name:&str,size:f32,color:rune::Color)->El {
    if name=="Screen" {return rune::icon(&Icon{name:"composer-screen",view:24.0,body:r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3" width="20" height="14" rx="2"/><path d="M12 17v4M8 21h8"/><circle cx="12" cy="10" r="3"/></g>"#},size).color(color).a11y_hidden();}
    macro_rules! icon {($name:literal)=>{&Icon{name:concat!("composer-",$name),view:24.0,body:include_str!(concat!("../assets/composer/",$name,".svg"))}};}
    let icon:&'static Icon=match name {"Paperclip"=>icon!("Paperclip"),"Cpu"=>icon!("Cpu"),"ChevronDown"=>icon!("ChevronDown"),"Mic"=>icon!("Mic"),"ArrowUp"=>icon!("ArrowUp"),"ArrowDown"=>icon!("ArrowDown"),"Square"=>icon!("Square"),"ChevronRight"=>icon!("ChevronRight"),_=>icon!("Expand")};
    rune::icon(icon,size).color(color).a11y_hidden()
}
pub fn tool(s:&State,key:&str,label:&str,disabled:bool,callback:impl Fn(&mut State,&mut Tx)+'static)->El {
    let t=s.preferences.theme();let send=key=="send-message";let mic=key=="record-audio";
    let padding = if crate::responsive::small(s) { 6.0 } else { 7.0 };
    let (side, icon, size) = match key {
        "attach-files" => (17.0 + 2.0 * padding, "Paperclip", 17.0),
        "toggle-composer" => (16.0 + 2.0 * padding, "Expand", 16.0),
        "record-audio" => (34.0, "Mic", 17.0),
        "record-screen" => (34.0, "Screen", 17.0),
        _ => (34.0, "ArrowUp", 14.0),
    };
    let light_disabled=send&&disabled&&s.preferences.mode==Mode::Light;
    let ink=if light_disabled{t.subtle}else if send{t.ink}else{t.muted};
    let mut button=el().key(key).role("button").label(label).help(label).focusable(true).disabled(disabled).size(side,side).min_w(side).min_h(side).center().radius(8.0)
        .fill(if light_disabled{t.row}else if send{appearance::mix(t.accent,t.surface,0.14)}else{rune::Color::TRANSPARENT})
        .opacity(if disabled&&!light_disabled{0.45}else{1.0}).focus_ring(2.0,3.0,t.accent).frame_motion(Anim::INSTANT).hover_motion(Anim::INSTANT,Anim::INSTANT);
    let glyph=symbol(icon,size,ink);
    if mic {button=button.hover_group().hover_fill(t.hover).child(glyph.group_color(t.text).group_motion(Anim::INSTANT,Anim::INSTANT)).help("Record audio prompt · Ctrl+R · up to 5 minutes").help_side(Side::Top).help_delay(0.35);}
    else if key=="record-screen"{button=button.hover_group().hover_fill(t.hover).child(glyph.group_color(t.text)).help_side(Side::Top).help_delay(0.35);}
    else {button=button.child(glyph);}
    if key=="toggle-composer" {button=button.help_keys(["Ctrl P · P"]).help_side(Side::Top).help_delay(0.35);}
    button.on_press(callback)
}
pub fn stop(s:&State)->El {
    let t=s.preferences.theme();
    let padding = if crate::responsive::small(s) { 6.0 } else { 7.0 };
    let width = (if s.controls.stopping { 81.0 } else { 46.0 }) + 2.0 * padding;
    row().key("stop-turn").role("button").label(if s.controls.stopping{"Stopping…"}else{"Stop"}).help("Stop the current response").focusable(true).disabled(s.controls.stopping)
        .w(width).min_w(width).h(17.05 + 2.0 * padding).px(padding).gap(6.0).center_y().radius(8.0).focus_ring(2.0,3.0,t.accent).frame_motion(Anim::INSTANT)
        .child(symbol("Square",12.0,t.muted)).child(text(if s.controls.stopping{"Stopping…"}else{"Stop"}).font(TextStyle::new(11.0,400.0).lh(17.05).tracking(0.4)).color(t.muted))
        .on_press(crate::session_controls::request_stop)
}
pub fn latest(s:&State)->El {
    let t=s.preferences.theme();
    let ink=appearance::mix(t.ink,t.text,0.85);
    el().pin(Some(0.0),None,Some(0.0),Some(12.0)).center()
        .child(el().key("jump-latest").role("button").label("Scroll to latest message").help("Scroll to latest message").help_side(Side::Top).help_delay(0.0)
            .focusable(true).cursor(rune::Cursor::Pointer).size(36.0,36.0).center().radius(8.0)
            .fill(appearance::mix(t.accent,t.surface,0.11)).border(1.0,appearance::mix(ink,t.surface,0.87))
            .outline(2.0,0.0,t.surface).shadow(4.0,12.0,rune::Color::BLACK.alpha(0.4))
            .focus_ring(2.0,3.0,t.accent).frame_motion(Anim::INSTANT)
            .child(symbol("ArrowDown",16.0,ink)).on_press(crate::compose_ui::jump_latest))
}
pub fn footer(s:&State,feedback:&str,interrupt:bool,disabled:bool)->El {
    let t=s.preferences.theme();
    let mut foot=row().key("composer-foot").w_full().pt(10.0).gap(8.0).center_y().flex_wrap();
    if !s.composer.expanded {
        foot=foot.child(row().gap(6.0).center_y()
            .child(el().key("composer-shortcut-hint").px(4.0).py(2.0).border(1.0,t.rule).radius(4.0)
                .child(text("Ctrl P · P").font(TextStyle::new(9.0,400.0).lh(9.5)).color(t.subtle)))
            .child(text("expand editor").font(TextStyle::new(10.0,400.0).lh(15.5)).color(t.subtle)));
    }
    foot=foot.child(el().grow(1.0));
    if interrupt {foot=foot.child(el().key("send-now").role("button").label("Send now / interrupt").focusable(true).disabled(disabled).focus_ring(2.0,3.0,t.accent)
        .child(text("Send now / interrupt").font(TextStyle::new(10.0,400.0).lh(15.5)).color(t.ink)).on_press(|s:&mut State,tx:&mut Tx|crate::composer::send(s,tx,"send")));}
    if !feedback.is_empty(){foot=foot.child(text(feedback).key("composer-feedback").role("status").font(TextStyle::new(10.0,400.0).lh(15.5)).color(t.subtle).min_w(0.0).shrink().wrap());}
    foot
}
pub fn storage(s:&State)->El {
    let t=s.preferences.theme();
    let expanded=crate::upload_storage::inline_open(s);
    let summary=row().key("composer-upload-storage").role("button").label("Upload storage").expanded(expanded)
        .controls(if expanded{"upload-storage-panel"}else{""}).focusable(true).h(17.05).gap(4.0).center_y().focus_ring(2.0,3.0,t.accent)
        .child(symbol(if expanded{"ChevronDown"}else{"ChevronRight"},8.0,t.subtle)).child(text("Upload storage").font(TextStyle::new(11.0,400.0).lh(17.05).tracking(0.4)).color(t.subtle))
        .on_press(crate::upload_storage::toggle_inline);
    let mut details=rune::col().mt(6.0).w_full().items_start().child(summary);
    if expanded { details=details.child(crate::upload_storage::view(s)); }
    details
}
