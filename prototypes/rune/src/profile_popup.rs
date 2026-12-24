//! Electron profile popover presentation; identity requests remain in identity.rs.
use crate::{State,appearance::{self,Mode},identity,shell::{self,Popup}};
use rune::{Align,Anim,Beat,El,Icon,ScrollSpec,Sequence,Side,TextStyle,Tx,col,el,row,text,text_input};

#[derive(Default)]pub struct ProfilePopup {pub anchor:Option<[f32;4]>,pub native_open:bool}
fn font(size:f32,weight:f32)->TextStyle{TextStyle::new(size,weight).lh(size*1.5).tracking(0.0)}
fn glyph(name:&str,size:f32,color:rune::Color)->El{
    macro_rules! icon{($name:literal)=>{&Icon{name:concat!("profile-",$name),view:24.0,body:include_str!(concat!("../assets/profile/",$name,".svg"))}};}
    let icon=match name{"X"=>icon!("X"),"CircleHelp"=>icon!("CircleHelp"),"RefreshCw"=>icon!("RefreshCw"),"ExternalLink"=>icon!("ExternalLink"),"ChevronDown"=>icon!("ChevronDown"),"ChevronRight"=>icon!("ChevronRight"),_=>icon!("UserRound")};
    rune::icon(icon,size).color(color).a11y_hidden()
}
fn avatar(s:&State)->El{
    let t=s.preferences.theme();let base=el().key("profile-avatar-large").size(46.0,46.0).radius(23.0).clip_rounded(23.0).fill(appearance::mix(t.accent,t.surface,0.22)).center().a11y_hidden();
    if let Some(image)=s.identity.avatar.as_ref().filter(|image|image.size().is_some()&&image.error().is_none()){return base.pixels_fit(image.pixels(),rune::SurfaceFit::Fill);}
    let initials=s.identity.profile.as_ref().map(|p|p.display_name.split_whitespace().take(2).filter_map(|word|word.chars().next()).flat_map(char::to_uppercase).collect::<String>()).unwrap_or_default();
    base.child(if initials.is_empty(){glyph("UserRound",23.0,t.ink)}else{text(initials).font(font(17.0,600.0)).color(t.ink)})
}
fn button(s:&State,key:&str,label:&str,disabled:bool,callback:impl Fn(&mut State,&mut Tx)+'static)->El{
    let t=s.preferences.theme();
    row().key(key).role("button").label(label).focusable(true).min_w(0.0).min_h(36.0).px(9.0).py(9.0).gap(6.0).center().radius(7.0).fill(t.row).border(1.0,t.rule).hover_fill(t.row).hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,2.0,t.ink)
        .disabled(disabled).opacity(if disabled{0.5}else{1.0}).on_press(callback)
}
fn native_tools(s:&State)->El{
    let t=s.preferences.theme();
    let mut out=col().key("profile-native-section").w_full().mt(12.0)
        .child(row().key("profile-native-toggle").role("button").label("Native client").expanded(s.profile_popup.native_open).controls("profile-native-tools").focusable(true).w_full().min_h(28.0).gap(6.0).center_y().focus_ring(2.0,2.0,t.ink)
            .child(text("Native client").font(font(10.0,400.0)).color(t.subtle).grow(1.0))
            .child(glyph(if s.profile_popup.native_open{"ChevronDown"}else{"ChevronRight"},12.0,t.subtle)).on_press(|s:&mut State|s.profile_popup.native_open=!s.profile_popup.native_open));
    if s.profile_popup.native_open{
        let mut tools=col().key("profile-native-tools").role("group").label("Native client tools").w_full().gap(6.0).pt(8.0);
        for(key,label,callback)in[
            ("diagnostics-toggle",if s.preferences.diagnostics{"Hide renderer diagnostics"}else{"Show renderer diagnostics"},toggle_diagnostics as fn(&mut State,&mut Tx)),
            ("replay-mode","Streaming replay",replay),("refresh","Refresh projects",refresh),
        ]{tools=tools.child(button(s,key,label,false,callback).child(text(label).font(font(10.0,400.0)).color(t.text).w_full().wrap()));}
        if !s.demo{tools=tools.child(button(s,"upload-storage-open","Upload storage",false,crate::upload_storage::open).child(text("Upload storage").font(font(10.0,400.0)).color(t.text)));}
        if cfg!(windows)&&!s.demo{tools=tools.child(button(s,"desktop-settings-open","Desktop notifications and quit",false,|s,tx|{s.shell.popup=Some(Popup::Desktop);tx.focus("popup-close",true);}).child(text("Desktop notifications and quit").font(font(10.0,400.0)).color(t.text).w_full().wrap()));}
        out=out.child(tools);
    }out
}
fn toggle_diagnostics(s:&mut State,_:&mut Tx){s.preferences.diagnostics=!s.preferences.diagnostics;s.save_preferences();}
fn replay(s:&mut State,tx:&mut Tx){shell::close(s,tx);crate::show_replay(s);}
fn refresh(s:&mut State,_:&mut Tx){crate::refresh(s);}
fn invalid(s:&State)->bool{s.identity.error.as_ref().is_some_and(|e|e.starts_with("Enter a Discord user ID"))}
fn identity_section(s:&State,viewport:f32)->El{
    let t=s.preferences.theme();let disabled=s.identity.loading||s.preferences.profile=="local";
    let label=row().w_full().h(22.0).gap(6.0).center_y()
        .child(text("Discord user ID").font(font(11.0,400.0)).color(t.text))
        .child(el().key("profile-id-help").role("button").label("How to find your Discord user ID").focusable(true).size(22.0,22.0).radius(5.0).center().hover_fill(t.hover).hover_group().hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,2.0,t.ink)
            .help("Discord → Settings → Advanced → Developer Mode.\nRight-click your own name → Copy User ID.\nThis only changes your display profile, not message authorship.").help_side(Side::Top).help_delay(0.35)
            .child(glyph("CircleHelp",14.0,t.muted).group_color(t.text).group_motion(Anim::INSTANT,Anim::INSTANT)));
    let input=text_input(&s.identity.input,font(11.0,400.0)).key("profile-id").label("Discord user ID").single_line().invalid(invalid(s)).described_by(if invalid(s){"identity-error"}else{""})
        .placeholder("Your Discord user ID",t.subtle).color(t.text).grow(1.0).min_w(0.0).h(36.0).padding(10.0).radius(7.0).fill(t.ground).border(1.0,if invalid(s){t.danger}else{t.rule}).focus_ring(2.0,2.0,t.ink)
        .on_edit(|s:&mut State|&mut s.identity.input).on_input_change(|s:&mut State,_:&mut Tx|{if invalid(s){s.identity.error=None;}}).on_submit(|s:&mut State,_:&mut Tx|{if !s.identity.loading{identity::connect(s);}});
    let mut section=col().key("profile-identity-section").role("group").label("Identity").w_full().mt(if s.identity.profile.is_some(){20.0}else{0.0}).pt(20.0).border_sides([1.0,0.0,0.0,0.0],t.rule)
        .child(text("IDENTITY").font(font(10.0,500.0).tracking(1.5)).color(t.muted).h(15.0).mb(14.0))
        .child(label).child(row().key("profile-user-input").w_full().mt(8.0).gap(8.0).child(input)
            .child(button(s,"profile-load",if s.identity.loading{"Loading…"}else{"Load profile"},s.identity.loading,|s,_|identity::connect(s))
                .child(text(if s.identity.loading{"Loading…"}else{"Load profile"}).font(TextStyle::new(10.0,400.0).lh(14.5)).color(t.text))));
    if let Some(error)=&s.identity.error{section=section.child(text(error).key("identity-error").role("alert").font(font(11.0,400.0)).color(t.danger).w_full().wrap().my(11.0));}
    let actions=if viewport<=360.0{col()}else{row()};
    let action_width=(360.0_f32.min(viewport-24.0)-38.0-8.0).max(0.0);
    section=section.child(actions.key("profile-identity-actions").w_full().mt(12.0).gap(8.0)
        .child(button(s,"profile-refresh","Refresh name & avatar",disabled,|s,_|identity::request(s,s.preferences.profile.clone())).w(if viewport<=360.0{action_width+8.0}else{action_width*1.3/2.3})
            .child(glyph("RefreshCw",12.0,t.text)).child(text("Refresh name & avatar").font(TextStyle::new(10.0,400.0).lh(14.5)).color(t.text)))
        .child(button(s,"profile-local","Use local profile",disabled,|s,_|{s.identity.input.clear();identity::request(s,"local".into());}).w(if viewport<=360.0{action_width+8.0}else{action_width/2.3})
            .child(text("Use local profile").font(TextStyle::new(10.0,400.0).lh(14.5)).color(t.text))));section
}
fn connection(s:&State)->El{
    let t=s.preferences.theme();let verified=!s.demo&&s.chat_header.connected();let loading=!s.demo&&s.inventory_busy&&s.chat_header.last_success_at.is_none();
    let label=if loading{"connecting"}else if verified{"connected"}else if s.chat_header.last_success_at.is_some(){"connection stale"}else{"disconnected"};
    let details=if s.demo{"Offline fixture · no network requests".into()}else if let Some(at)=s.chat_header.last_success_at{
        use chrono::TimeZone;chrono::Local.timestamp_millis_opt(at.min(i64::MAX as u64)as i64).single().map(|time|format!("Last updated {}",time.format("%X"))).unwrap_or_else(||"Last successful update unavailable.".into())
    }else if loading{"Waiting for the first successful update.".into()}else{"Cannot reach the dashboard server.".into()};
    let mut dot=el().key("profile-backend-dot").size(5.0,5.0).radius(3.0).fill(if verified{if s.preferences.mode==Mode::Light{appearance::hex("#16a34a")}else{t.working}}else if loading{t.subtle}else{t.warning}).mt(6.0).a11y_hidden();
    const PULSE:&[Beat]=&[Beat::new(0.0),Beat::new(1.0).opacity(0.45).scale(0.8),Beat::new(2.0)];
    if verified{dot=dot.sequence(Sequence::new(PULSE).repeating());}
    row().key("profile-connection").w_full().px(18.0).pt(14.0).pb(13.0).gap(10.0).fill(t.ground).border_sides([1.0,0.0,0.0,0.0],t.rule).child(dot)
        .child(col().grow(1.0).min_w(0.0).child(text(format!("Backend · {label}")).key("profile-backend-label").font(font(10.0,500.0)).color(t.text))
            .child(text(details).font(font(9.0,400.0)).color(t.muted).mt(4.0).w_full().wrap())
            .child(text("Connection status, not Discord presence").font(font(9.0,400.0)).color(t.muted).mt(4.0).w_full().wrap()))
}
pub fn view(s:&State,viewport:(f32,f32))->El{
    let t=s.preferences.theme();let max_height=s.profile_popup.anchor.map_or(viewport.1-24.0,|[_,y,_,h]|y+h-12.0).min(viewport.1-24.0).max(0.0);
    let name=s.identity.profile.as_ref().map_or("Local operator",|p|p.display_name.as_str());let username=s.identity.profile.as_ref().map_or("Your space, on this machine".into(),|p|format!("@{}",p.username));
    let identity=row().key("profile-identity").grow(1.0).min_w(0.0).py(4.0).gap(12.0).center_y().child(avatar(s))
        .child(col().grow(1.0).min_w(0.0).child(text(name).font(TextStyle::new(14.0,600.0).lh(19.6)).color(t.text).w_full().wrap_anywhere())
            .child(text(username).font(font(11.0,400.0)).color(t.muted).mt(3.0).w_full().wrap_anywhere())
            .child(el().key("profile-origin-badge").self_start().mt(7.0).px(6.0).py(2.0).radius(5.0).fill(appearance::mix(t.accent,t.surface,0.13))
                .child(text(if s.identity.profile.is_some(){"From Discord"}else{"Local profile"}).font(font(9.0,400.0)).color(t.ink))));
    let header=row().key("profile-popup-heading").w_full().px(14.0).py(12.0).gap(8.0).center_y().child(identity)
        .child(el().key("popup-close").role("button").label("Close profile popup").help("Close profile popup").focusable(true).size(32.0,32.0).radius(8.0).center().hover_group().hover_fill(t.hover).hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,2.0,t.ink)
            .child(glyph("X",18.0,t.muted).group_color(t.text).group_motion(Anim::INSTANT,Anim::INSTANT)).on_press(shell::close));
    let mut body=col().key("profile-popup-body").w_full().px(18.0).pb(18.0);
    if let Some(profile)=s.identity.profile.as_ref().filter(|p|identity::valid_id(&p.id)){
        let url=format!("https://discord.com/users/{}",profile.id);
        body=body.child(row().key("discord-profile").label("View Discord profile").focusable(true).w_full().min_h(44.0).gap(11.0).center_y().hover_fill(t.hover).hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,-3.0,t.ink)
            .child(glyph("UserRound",16.0,t.muted)).child(text("View Discord profile").font(font(12.0,400.0)).color(t.text).grow(1.0).min_w(0.0))
            .child(glyph("ExternalLink",13.0,t.muted)).on_press(move|s:&mut State,tx:&mut Tx|{if let Err(error)=tx.open_url_redacted(&url){s.identity.error=Some(error.to_string());}}).role("link"));
    }
    body=body.child(identity_section(s,viewport.0)).child(native_tools(s));
    if let Some(error)=&s.shell.error{body=body.child(text(error).role("alert").font(font(11.0,400.0)).color(t.danger).w_full().wrap());}
    col().key("dock-popup").role("dialog").label("Profile and preferences").w(360.0_f32.min((viewport.0-24.0).max(1.0))).max_h(max_height).padding(1.0).radius(15.0).clip_rounded(15.0).fill(t.surface).border(1.0,appearance::mix(t.muted,t.surface,0.25))
        .shadow(14.0,45.0,rune::Color::BLACK.alpha(1.0/3.0)).frame_motion(Anim::INSTANT).anchored_fit("profile-trigger",Side::Right,Align::End,20.0).anchored_margin(12.0)
        .focus_return("profile-trigger").modal_tx(true,shell::close).child(header)
        .child(body.min_h(0.0).max_h((max_height-175.0).max(0.0)).scroll(ScrollSpec::default())).child(connection(s))
}

#[cfg(test)]mod tests{
    use super::*;
    fn click(rt:&mut rune::Runtime<State>,key:&str){let(x,y)=rt.find(key).unwrap_or_else(||panic!("missing {key}"));rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);}
    fn runtime(size:(f32,f32))->rune::Runtime<State>{
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;s.preferences=appearance::Preferences::default();s.preferences.profile="local".into();s.identity.profile=None;
        let mut rt=rune::Runtime::new(s,crate::ui::view,size,rune::Env::new(true,1.0));rt.on_key=Some(shell::input_key);rt.frame(0.0);click(&mut rt,"profile-trigger");rt
    }
    #[test]fn matches_width_avatar_and_form_controls(){
        let rt=runtime((1440.0,940.0));
        assert_eq!(rt.presented("dock-popup").unwrap().0[2],360.0);
        assert_eq!(&rt.presented("profile-avatar-large").unwrap().0[2..],&[46.0,46.0]);
        assert_eq!(rt.presented("profile-id").unwrap().0[3],36.0);
        assert_eq!(rt.presented("profile-id-help").unwrap().0[2],22.0);
        assert!(rt.find("profile-native-tools").is_none());
    }
    #[test]fn invalid_id_is_announced_without_outgoing_prompts(){
        let mut rt=runtime((1440.0,940.0));click(&mut rt,"profile-load");assert!(invalid(&rt.state));assert!(rt.find("identity-error").is_some());assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn native_tools_are_explicit_and_collapsible(){
        let mut rt=runtime((1440.0,940.0));click(&mut rt,"profile-native-toggle");assert!(rt.find("diagnostics-toggle").is_some());click(&mut rt,"profile-native-toggle");assert!(rt.find("diagnostics-toggle").is_none());
    }
    #[test]fn close_and_escape_restore_profile_focus(){
        let mut rt=runtime((1440.0,940.0));click(&mut rt,"popup-close");assert!(rt.state.shell.popup.is_none());assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("profile-trigger")&&e.focused));
        click(&mut rt,"profile-trigger");rt.key(rune::Key::Escape.into());rt.frame(0.0);assert!(rt.state.shell.popup.is_none());
    }
    #[test]fn short_window_keeps_footer_inside_popup(){
        let rt=runtime((1120.0,680.0));let panel=rt.presented("dock-popup").unwrap().0;let footer=rt.presented("profile-connection").unwrap().0;
        assert!(panel[1]>=12.0);assert!(panel[1]+panel[3]<=668.0);assert!(footer[1]+footer[3]<=panel[1]+panel[3]);
    }
}
