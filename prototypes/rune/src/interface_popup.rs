//! Measured Electron interface popover; native-only tools stay in the profile menu.
use crate::{State, appearance::{self, Dark, Light, Mode, Palette}, shell::{self, Popup}};
use rune::{Align, Anim, Curve, Easing, El, Icon, ScrollSpec, Side, TextStyle, Tx, col, el, row, text};

pub(crate) fn glyph(name:&str,size:f32,color:rune::Color)->El {
    macro_rules! icon {($name:literal)=>{&Icon{name:concat!("interface-",$name),view:24.0,body:include_str!(concat!("../assets/interface/",$name,".svg"))}};}
    let icon:&'static Icon=match name {"Settings"=>icon!("Settings"),"X"=>icon!("X"),"Github"=>icon!("Github"),_=>icon!("Keyboard")};
    rune::icon(icon,size).color(color).a11y_hidden()
}
fn heading(s:&State,label:&str)->El {
    text(label).font(TextStyle::new(10.0,500.0).lh(15.0).tracking(1.5)).color(s.preferences.theme().muted).h(15.0).w_full()
}
fn field(s:&State,label:&str)->El {text(label).font(TextStyle::new(10.0,400.0).lh(15.0)).color(s.preferences.theme().subtle).h(15.0).w_full()}
fn accent(s:&State,palette:Palette,name:&str)->El {
    let t=s.preferences.theme();let selected=s.preferences.palette==palette;
    el().key(format!("palette-{name}")).role("button").label(format!("{name} accent")).help(format!("{name} accent")).help_side(Side::Top).help_delay(0.35)
        .checked(selected).focusable(true).size(23.0,23.0).radius(6.0).fill(palette.color()).center()
        .outline(if selected {1.0}else{0.0},2.0,t.text).focus_ring(2.0,2.0,t.ink).frame_motion(Anim::INSTANT)
        .child(text(if selected {"✓"}else{""}).font(TextStyle::new(14.0,400.0).lh(21.0)).color(appearance::hex("#17171e")))
        .on_press(move|s:&mut State|{s.preferences.palette=palette;s.save_preferences();})
}
fn background(s:&State,name:&str,preview:appearance::Theme,selected:bool,change:impl Fn(&mut State,&mut Tx)+'static)->El {
    let t=s.preferences.theme();
    el().key(format!("background-{name}")).role("button").label(format!("{name} theme")).help(format!("{name} theme")).help_side(Side::Top).help_delay(0.35)
        .checked(selected).focusable(true).size(23.0,23.0).radius(6.0).clip_rounded(6.0).center().focus_ring(2.0,2.0,t.ink).frame_motion(Anim::INSTANT)
        .linear_gradient(135.0_f32.to_radians(),[(0.0,preview.ground),(0.5,preview.ground),(0.5,preview.surface),(1.0,preview.surface)])
        .border(if selected{2.0}else{1.0},if selected{t.text}else{appearance::hex("#56606d66")})
        .child(text(if selected{"✓"}else{""}).font(TextStyle::new(14.0,400.0).lh(21.0)).color(t.text)).on_press(change)
}
fn notification(s:&State,id:&'static str,label:&str,checked:bool,disabled:bool)->El {
    let t=s.preferences.theme();
    row().key(format!("desktop-{id}")).role("switch").label(label).checked(checked).focusable(true).disabled(disabled)
        .w_full().h(43.0).min_h(43.0).gap(16.0).center_y().focus_ring(2.0,2.0,t.ink).frame_motion(Anim::INSTANT)
        .child(text(label).font(TextStyle::new(11.0,400.0).lh(16.5).tracking(0.4)).color(t.text).grow(1.0).min_w(0.0).wrap())
        .child(el().key(format!("desktop-{id}-track")).size(32.0,19.0).radius(20.0).fill(if checked{t.accent}else{t.hover}).border(1.0,t.rule).opacity(if disabled{0.45}else{1.0})
            .child(el().absolute(if checked{17.0}else{4.0},4.0).size(11.0,11.0).radius(6.0).fill(if checked{t.ground}else{t.muted})))
        .help(if id=="close-to-tray"&&disabled{"Close to tray requires the native system tray to be available."}else if disabled{"Resume notifications to change this preference."}else{""})
        .on_press(move|s:&mut State|crate::desktop::change_preference(s,id))
}
fn link(s:&State,key:&str,label:&str,icon:&str,width:f32,action:impl Fn(&mut State,&mut Tx)+'static)->El {
    let t=s.preferences.theme();let motion=Curve::tween(0.15,Easing::cubic(0.4,0.0,0.2,1.0));
    row().key(key).role(if key=="interface-github"{"link"}else{"button"}).label(if key=="interface-github"{"ThreadDeck on GitHub"}else{label}).help(if key=="interface-github"{"View ThreadDeck on GitHub"}else{label}).help_side(Side::Top).help_delay(0.35)
        .focusable(true).w(width).h(32.0).px(6.0).center_y().gap(8.0).radius(8.0).hover_group().hover_fill(t.hover).hover_motion(motion,motion).focus_ring(2.0,2.0,t.ink)
        .child(glyph(icon,if icon=="Keyboard"{20.0}else{13.0},t.muted).group_color(t.text).group_motion(motion,motion))
        .child(text(label).font(TextStyle::new(10.0,400.0).lh(15.0)).color(t.muted).group_color(t.text).group_motion(motion,motion)).on_press(action)
}
pub fn view(s:&State,viewport:(f32,f32))->El {
    let t=s.preferences.theme();
    // Like useDockPopover, follow the real trigger even after scrolling the rail.
    let bottom = s.shell.rail.settings_bottom.unwrap_or(viewport.1 - 12.0);
    let max_height = (bottom.min(viewport.1 - 12.0) - 12.0).max(0.0);
    let storage = s.shell.popup == Some(Popup::Storage);
    let (title, leading, body) = if storage {
        let back = el().key("storage-back").role("button").label("Back to settings").focusable(true).size(32.0,32.0).center().radius(8.0).hover_fill(t.hover).focus_ring(2.0,2.0,t.ink)
            .child(shell::icon(s,"ArrowLeft",17.0,t.muted)).on_press(crate::upload_storage::back);
        ("Upload storage", back, crate::upload_storage::view(s))
    } else { ("Settings", glyph("Settings",17.0,t.muted), settings_body(s)) };
    col().key("dock-popup").role("dialog").label(title).w(380.0_f32.min(viewport.0-24.0)).max_h(max_height).padding(1.0).fill(t.surface).border(1.0,appearance::mix(t.muted,t.surface,0.25)).radius(15.0)
        .shadow(14.0,45.0,rune::Color::BLACK.alpha(1.0/3.0)).frame_motion(Anim::INSTANT)
        .anchored_fit("settings-trigger",Side::Right,Align::End,20.0).anchored_margin(12.0).focus_return("settings-trigger").modal_tx(true,shell::close)
        .child(row().key("interface-heading").w_full().h(68.0).min_h(68.0).px(18.0).center_y().gap(8.0)
            .child(leading)
            .child(text(title).key("interface-title").font(TextStyle::new(13.0,500.0).lh(17.0).tracking(0.2)).color(t.text).grow(1.0).min_w(0.0))
            .child(el().key("popup-close").role("button").label("Close settings").help("Close settings").focusable(true).size(32.0,32.0).radius(8.0).center().hover_group().hover_fill(t.hover).hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,2.0,t.ink)
                .child(glyph("X",18.0,t.muted).group_color(t.text).group_motion(Anim::INSTANT,Anim::INSTANT)).on_press(shell::close)))
        .child(body.min_h(0.0).max_h((max_height-70.0).max(0.0)).scroll(ScrollSpec::default()))
}
fn settings_body(s:&State)->El {
    let t=s.preferences.theme();
    let palettes=row().key("interface-palettes").role("group").label("Accent color").gap(7.0).h(23.0)
        .children([(Palette::Pink,"pink"),(Palette::Lavender,"lavender"),(Palette::Blue,"blue"),(Palette::Green,"green"),(Palette::Peach,"peach")].into_iter().map(|(value,name)|accent(s,value,name)));
    let mut backgrounds=row().key("interface-backgrounds").role("group").label(if s.preferences.mode==Mode::Dark{"Dark theme background"}else{"Light theme background"}).gap(7.0).h(23.0);
    if s.preferences.mode==Mode::Dark {
        for (value,name) in [(Dark::Original,"Original"),(Dark::Charcoal,"Charcoal"),(Dark::Midnight,"Midnight"),(Dark::Graphite,"Graphite")] {
            let preview=appearance::Preferences{dark:value,..Default::default()}.theme();backgrounds=backgrounds.child(background(s,name,preview,s.preferences.dark==value,move|s,_|{s.preferences.dark=value;s.save_preferences();}));
        }
    } else {
        for (value,name) in [(Light::Original,"Original"),(Light::Porcelain,"Porcelain"),(Light::Paper,"Paper"),(Light::Slate,"Slate")] {
            let preview=appearance::Preferences{mode:Mode::Light,light:value,..Default::default()}.theme();backgrounds=backgrounds.child(background(s,name,preview,s.preferences.light==value,move|s,_|{s.preferences.light=value;s.save_preferences();}));
        }
    }
    let interface=col().key("interface-section").w_full().border_sides([1.0,0.0,0.0,0.0],t.rule).pt(20.0)
        .child(heading(s,"INTERFACE")).child(el().h(14.0)).child(field(s,"Accent color")).child(el().h(9.0)).child(palettes)
        .child(el().h(14.0)).child(field(s,"Background")).child(el().h(9.0)).child(backgrounds);
    let desktop=s.desktop.borrow();let p=&desktop.preferences;
    let mut notifications=col().key("interface-notifications").w_full().border_sides([1.0,0.0,0.0,0.0],t.rule).pt(20.0)
        .child(heading(s,"NOTIFICATIONS")).child(el().h(14.0));
    for (id,label,checked) in [("paused","Pause all notifications",p.paused),("completion","When a session finishes",p.completion_alerts),("attention","When attention is needed",p.attention_alerts),("sounds","Play notification sounds",p.sounds),("close-to-tray","Close to tray",p.close_to_tray)] {
        let disabled=if id=="close-to-tray"{!crate::desktop::tray_available(&desktop)}else{id!="paused"&&p.paused};
        notifications=notifications.child(notification(s,id,label,checked,disabled));
    }
    if let Some(error)=&desktop.error {notifications=notifications.child(text(error.clone()).key("interface-notification-error").role("alert").font(TextStyle::new(11.0,400.0).lh(18.7)).color(t.danger).w_full().wrap());}
    let links=row().key("interface-links").w_full().pt(15.0).gap(6.0).border_sides([1.0,0.0,0.0,0.0],t.rule)
        .child(link(s,"interface-github","GitHub","Github",69.0,|s,tx|{if let Err(error)=tx.open_url_redacted("https://github.com/minollisantiago/ThreadDeck"){s.shell.error=Some(error.to_string());}}))
        .child(link(s,"shortcuts-open","Keyboard shortcuts","Keyboard",148.0,crate::keyboard_reference::open));
    let drive = &Icon{name:"interface-drive",view:24.0,body:r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="M3 12 6 5h12l3 7v7H3zM3 12h18M6 16h1m2 0h1"/>"#};
    let storage = row().key("upload-storage-open").role("button").label("Upload storage").focusable(true).focus_ring(2.0,2.0,t.ink)
        .w_full().h(56.0).border_sides([1.0,0.0,0.0,0.0],t.rule).gap(10.0).center_y().hover_fill(t.hover)
        .child(rune::icon(drive,16.0).color(t.muted).a11y_hidden())
        .child(text("Upload storage").font(TextStyle::new(12.0,400.0)).color(t.text).grow(1.0))
        .child(text(crate::upload_storage::summary(s)).font(TextStyle::new(11.0,400.0)).color(t.muted))
        .child(shell::icon(s,"ChevronRight",15.0,t.muted)).on_press(crate::upload_storage::open);
    let mut body=col().key("interface-body").w_full().px(18.0).pb(18.0).child(interface).child(el().h(20.0)).child(notifications).child(el().h(14.0)).child(storage).child(links);
    if let Some(error)=&s.shell.error {body=body.child(text(error.clone()).role("alert").font(TextStyle::new(11.0,400.0)).color(t.danger).w_full().wrap());}
    body
}

#[cfg(test)]
mod tests {
    use super::*;
    fn runtime(light:bool)->rune::Runtime<State> {
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;
        s.preferences=appearance::Preferences{mode:if light{Mode::Light}else{Mode::Dark},dark:Dark::Graphite,..Default::default()};
        let mut rt=rune::Runtime::new(s,crate::ui::view,(1440.0,940.0),rune::Env::new(!light,1.0));rt.on_key=Some(shell::input_key);rt.frame(0.0);
        click(&mut rt,"settings-trigger");rt
    }
    fn click(rt:&mut rune::Runtime<State>,key:&str){let(x,y)=rt.find(key).unwrap_or_else(||panic!("missing {key}"));rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);}
    #[test] fn production_popup_dimensions_and_section_positions_match_in_both_modes(){
        for light in[false,true]{let rt=runtime(light);
            assert_eq!(rt.presented("dock-popup").unwrap().0,[82.0,163.0,380.0,646.0]);
            for(key,rect)in[("interface-heading",[83.0,164.0,378.0,68.0]),("interface-section",[101.0,232.0,342.0,157.0]),("interface-notifications",[101.0,409.0,342.0,264.0]),("desktop-paused",[101.0,458.0,342.0,43.0]),("desktop-paused-track",[411.0,470.0,32.0,19.0]),("upload-storage-open",[101.0,687.0,342.0,56.0]),("interface-links",[101.0,743.0,342.0,47.0])]{assert_eq!(rt.presented(key).unwrap().0,rect,"{key}");}
            assert!(rt.find("mode-dark").is_none());assert!(rt.find("diagnostics-toggle").is_none());
        }
    }
    #[test] fn every_palette_and_background_remains_selectable_without_closing(){
        let mut rt=runtime(false);
        for(name,palette)in[("pink",Palette::Pink),("lavender",Palette::Lavender),("blue",Palette::Blue),("green",Palette::Green),("peach",Palette::Peach)]{
            click(&mut rt,&format!("palette-{name}"));assert!(rt.state.preferences.palette==palette);assert!(rt.state.shell.popup==Some(Popup::Interface));
        }
        for(name,value)in[("Original",Dark::Original),("Charcoal",Dark::Charcoal),("Midnight",Dark::Midnight),("Graphite",Dark::Graphite)]{click(&mut rt,&format!("background-{name}"));assert!(rt.state.preferences.dark==value);}
        rt.state.preferences.mode=Mode::Light;rt.frame(0.0);
        for(name,value)in[("Original",Light::Original),("Porcelain",Light::Porcelain),("Paper",Light::Paper),("Slate",Light::Slate)]{click(&mut rt,&format!("background-{name}"));assert!(rt.state.preferences.light==value);}
    }
    #[test] fn switches_change_native_preferences_and_pause_blocks_dependents(){
        let mut rt=runtime(false);click(&mut rt,"desktop-sounds");assert!(!rt.state.desktop.borrow().preferences.sounds);
        click(&mut rt,"desktop-paused");assert!(rt.state.desktop.borrow().preferences.paused);
        click(&mut rt,"desktop-completion");assert!(rt.state.desktop.borrow().preferences.completion_alerts);
        crate::desktop::change_preference(&mut rt.state,"sounds");assert!(!rt.state.desktop.borrow().preferences.sounds);
        click(&mut rt,"desktop-paused");click(&mut rt,"desktop-completion");assert!(!rt.state.desktop.borrow().preferences.completion_alerts);
        click(&mut rt,"desktop-attention");assert!(!rt.state.desktop.borrow().preferences.attention_alerts);
        click(&mut rt,"desktop-close-to-tray");assert!(!rt.state.desktop.borrow().preferences.close_to_tray);
        assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn escape_and_close_restore_settings_focus(){
        let mut rt=runtime(false);click(&mut rt,"popup-close");assert!(rt.state.shell.popup.is_none());
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("settings-trigger")&&e.focused));
        click(&mut rt,"settings-trigger");rt.key(rune::Key::Escape.into());rt.frame(0.0);assert!(rt.state.shell.popup.is_none());
    }
    #[test] fn keyboard_reference_traps_focus_and_dismisses_from_the_backdrop(){
        let mut rt=runtime(false);click(&mut rt,"shortcuts-open");
        assert!(rt.state.shell.popup==Some(Popup::Shortcuts));assert!(rt.find("interface-heading").is_none());
        click(&mut rt,"reference-commands");assert!(rt.find("reference-filter").is_none());
        for _ in 0..6 {rt.key(rune::Key::Tab.into());rt.frame(0.0);
            assert!(rt.elements().iter().any(|e|e.focused && e.path.contains("keyboard-reference")));}
        rt.pointer_down(50.0,50.0);rt.pointer_up(50.0,50.0);rt.frame(0.0);
        assert!(rt.state.shell.popup.is_none());
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("settings-trigger")&&e.focused));
    }
    #[test] fn native_tools_are_preserved_in_the_profile_menu(){let mut rt=runtime(false);click(&mut rt,"popup-close");click(&mut rt,"profile-trigger");assert!(rt.find("diagnostics-toggle").is_none());click(&mut rt,"profile-native-toggle");assert!(rt.find("diagnostics-toggle").is_some());assert!(rt.find("replay-mode").is_some());}
    #[test] fn open_popup_traps_tab_navigation_and_guards_hidden_actions(){
        let mut rt=runtime(false);
        for _ in 0..20{rt.key(rune::Key::Tab.into());rt.frame(0.0);let focused=rt.elements().into_iter().find(|e|e.focused).unwrap();assert!(focused.path.contains("dock-popup"));}
        for key in[rune::Key::Command('k'),rune::Key::Enter]{rt.key(rune::KeyEvent{key,mods:rune::Mods{cmd:true,..Default::default()}});rt.frame(0.0);}
        assert!(rt.state.shell.popup==Some(Popup::Interface));assert!(!rt.state.finder.active);assert!(rt.state.composer.outgoing.is_empty());
    }
}
