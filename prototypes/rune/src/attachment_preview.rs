//! Native document preview. Rendering remains an explicit, isolated companion.
use crate::{State,attachments,dialogs};
use rune::{El,GrowthSpec,ScrollSpec,TextStyle,Tx,col,el,row,text};
pub fn close(s:&mut State,tx:&mut Tx){let opener=s.preview.opener.clone();s.preview.close();tx.focus(opener,true);}
pub fn input_key(s:&mut State,event:&rune::KeyEvent,tx:&mut Tx)->bool{
    if s.preview.html_permission_open(){return false;}
    if event.key==rune::Key::Escape{close(s,tx);return true;}
    event.mods.cmd&&event.key==rune::Key::Enter
}
fn control(s:&State,key:&str,label:&str,glyph:&str,callback:impl Fn(&mut State,&mut Tx)+'static)->El{
    let t=s.preferences.theme();dialogs::press(row().key(key).role("button").label(label).focusable(true).min_h(24.0).gap(7.0).center_y().radius(4.0).hover_fill(t.row).focus_ring(2.0,2.0,t.ink)
        .child(attachments::preview_icon(glyph,14.0,t.muted)).child(text(label).font(dialogs::font(12.0)).color(t.muted)),callback)
}
pub fn view(s:&State)->El{
    let t=s.preferences.theme();let p=&s.preview;
    let mut toolbar=row().key("preview-toolbar").w_full().px(20.0).py(14.0).gap(14.0).center_y().flex_wrap().border_sides([0.0,0.0,1.0,0.0],t.rule)
        .child(control(s,"close-preview","Back to chat","ArrowLeft",close)
            .child(el().h(18.0).px(4.0).radius(4.0).border(1.0,t.rule).center().child(text("Esc").font(dialogs::font(9.0)).color(t.subtle))))
        .child(text(&p.title).key("preview-filename").font(dialogs::font(12.0)).color(t.text).grow(1.0).min_w(100.0).wrap_anywhere());
    if p.html.is_some(){
        toolbar=toolbar.child(control(s,"preview-source","Source","FileCode2",|s,tx|{s.preview.source();s.preview.status="HTML source · renderer stopped".into();tx.focus("preview-source-scroll",true);}).checked(!p.html_rendered))
            .child(control(s,"render-html-preview","Preview","Eye",attachments::render_html).checked(p.html_rendered).help("Render HTML inside this chat panel · choose Safe or Unsafe before rendering"));
    }
    toolbar=toolbar.child(control(s,"copy-preview",if p.copying{"Copying…"}else if p.text_characters>32_000{"Copy preview"}else{"Copy"},"Copy",attachments::copy_preview).disabled(p.copying||p.text.is_none()))
        .child(control(s,"download-preview",if s.downloads.busy{"Saving…"}else{"Download"},"Download",attachments::save_preview).disabled(s.downloads.busy||p.file.as_ref().is_none_or(|(_,f)|f.size>50*1024*1024)));
    let mut body=col().key("attachment-preview").role("region").label(format!("Preview {}",p.title)).w_full().grow(1.0).min_h(0.0).child(toolbar)
        .on_key_preview(|s:&mut State,event:&rune::KeyEvent,_:&mut Tx|{if event.key==rune::Key::Tab&&!event.mods.cmd&&!event.mods.alt{s.preview.html_focus_previous=event.mods.shift;}false})
        .on_mount(|_:&mut State,tx:&mut Tx|tx.focus("close-preview",true));
    if p.html_rendered&&p.html.is_some(){
        let slot=el().key("preview-html-view").role("webview").label(if p.html_mode==Some(crate::html_policy::Mode::Interactive){"Interactive HTML attachment · scripts and network enabled"}else{"Static HTML attachment · no scripts or network"})
            .focusable(true).w_full().h_full().fill(if p.html_ready{rune::Color::WHITE}else{t.surface}).frame_motion(rune::Anim::INSTANT).native_view(&p.html_slot)
            .on_layout_tx(|s:&mut State,[_,_,w,h],tx|{if s.preview.html_bounds!=(w,h){s.preview.html_bounds=(w,h);tx.request_poll();}})
            .on_focus_change(|s:&mut State,focused,_|{if focused{if let Some(renderer)=&s.preview.renderer{renderer.focus(s.preview.html_focus_previous);}}});
        let mut area=el().key("preview-html-viewport").w_full().grow(1.0).min_h(0.0).clip_rounded(0.0).child(slot);
        // Leave the loading layer transparent so the native container remains
        // available before the browser is ready. Actual embedding requires a
        // live window; Rune's offscreen --snap runner has no Win32 parent.
        if !p.html_ready{area=area.child(el().key("preview-browser-state").role(if p.html_pending||p.renderer.is_some(){"status"}else{"alert"}).absolute(0.0,0.0).w_full().h_full().padding(24.0).center()
            .child(text(&p.status).font(dialogs::font(12.0)).color(t.muted).w_full().wrap()));}
        body=body.child(area);
    }else if p.text.is_some(){
        body=body.child(col().key("preview-source-scroll").role("region").label("Attachment source").focusable(true).focus_ring(1.0,-1.0,t.rule).w_full().grow(1.0).min_h(0.0).padding(20.0).scroll(ScrollSpec::default())
            .child(col().key("preview-source-rows").w_full().growth(GrowthSpec::default()).virtual_rows(p.lines.len(),22.2,|_,i|format!("preview-line-{i}").into(),|s:&State,i|{
                let t=s.preferences.theme();row().w_full().gap(14.0)
                    .child(text((i+1).to_string()).key(format!("preview-line-number-{i}")).font(TextStyle::new(12.0,400.0).lh(22.2).mono()).color(t.subtle).w(36.0).unselectable().a11y_hidden())
                    .child(text(if s.preview.lines[i].is_empty(){" "}else{&s.preview.lines[i]}).selectable(true).font(TextStyle::new(12.0,400.0).lh(22.2).mono()).color(t.text).grow(1.0).min_w(0.0).wrap_anywhere())
            })));
    }else{
        body=body.child(col().key("preview-state").role("status").w_full().grow(1.0).min_h(0.0).padding(24.0).center().gap(14.0)
            .child(attachments::preview_icon("FileText",28.0,t.subtle))
            .child(text(&p.status).font(dialogs::font(12.0)).color(t.muted).w_full().wrap()));
    }
    let mut foot=col().key("preview-footer").w_full().px(20.0).py(10.0).gap(6.0).border_sides([1.0,0.0,0.0,0.0],t.rule)
        .child(text(&p.status).key("preview-status").role("status").font(dialogs::font(10.0)).color(t.subtle).w_full().wrap());
    if p.html.is_some(){
        let interactive=p.html_mode==Some(crate::html_policy::Mode::Interactive);
        let mut mode=row().key("preview-mode-controls").w_full().gap(12.0).center_y().flex_wrap()
            .child(text(match p.html_mode{None=>"Source only · choose a preview mode to render this HTML attachment",Some(crate::html_policy::Mode::Safe) if !p.html_rendered=>"Safe mode selected · Source only",Some(crate::html_policy::Mode::Safe)=>"Static sandbox · no scripts or network",Some(crate::html_policy::Mode::Interactive) if !p.html_rendered=>"Interactive mode selected · Source only",Some(crate::html_policy::Mode::Interactive)=>"Trusted interactive sandbox · scripts and network enabled"}).key("preview-mode-label").font(dialogs::font(10.0)).color(if interactive{t.warning}else{t.subtle}).grow(1.0).min_w(0.0).wrap());
        if p.html_mode.is_some(){mode=mode.child(control(s,"preview-change-mode",if interactive{"Switch to safe preview"}else{"Enable interactive preview…"},"Eye",move|s,tx|{if interactive{attachments::use_safe_html(s,tx);}else{attachments::request_html_permission(s,tx);}}));}
        foot=foot.child(mode);
    }
    if p.text_characters>32_000{foot=foot.child(text(format!("Source truncated: first 32,000 of {} characters · Copy copies only this preview. Download saves the full file.",p.text_characters)).key("preview-truncation").role("status").font(dialogs::font(10.0)).color(t.warning).w_full().wrap());}
    if let Some(status)=&p.copy_status{foot=foot.child(text(status).key("preview-copy-status").role("status").font(dialogs::font(10.0)).color(t.muted).w_full().wrap());}
    if let Some(status)=s.downloads.error.as_ref().or(s.downloads.status.as_ref()){foot=foot.child(text(status).role(if s.downloads.error.is_some(){"alert"}else{"status"}).font(dialogs::font(10.0)).color(if s.downloads.error.is_some(){t.danger}else{t.muted}).w_full().wrap());}
    body.child(foot)
}
pub fn permission(s:&State)->El{
    if !s.preview.html_permission_open(){return el();}let t=s.preferences.theme();
    let choose_safe=|s:&mut State,tx:&mut Tx|attachments::choose_html_mode(s,crate::html_policy::Mode::Safe,tx);
    let button=|key:&str,label:&str,mode:crate::html_policy::Mode|dialogs::press(el().key(key).role("button").label(label).focusable(true).w(0.0).grow(1.0).min_w(0.0).px(12.0).py(8.0).radius(8.0).border(1.0,t.rule).center().hover_fill(t.row).focus_ring(2.0,2.0,t.ink)
        .child(text(label).font(TextStyle::new(13.0,400.0).lh(22.1)).color(t.ink)),move|s,tx|attachments::choose_html_mode(s,mode,tx));
    dialogs::overlay("html-preview-permission","Trust this HTML file?","preview-source",choose_safe).described_by("html-preview-permission-description").fill(rune::Color::BLACK.alpha(11.0/15.0))
        .on_mount(|_:&mut State,tx:&mut Tx|tx.focus("html-preview-safe",true))
        .child(dialogs::frame(s,"html-preview-permission-panel",480.0).padding(23.0)
            .child(text("Trust this HTML file?").font(TextStyle::new(18.0,400.0).lh(30.6)).color(t.text).mb(12.0))
            .child(text("Interactive preview runs the file’s JavaScript and allows network requests. It can send information to external sites.").key("html-preview-permission-description").font(TextStyle::new(13.0,400.0).lh(22.1)).color(t.muted).w_full().wrap())
            .child(text("Only enable it for files you trust.").font(TextStyle::new(13.0,700.0).lh(22.1)).color(t.warning).w_full().wrap())
            .child(row().w_full().gap(12.0).mt(20.0).child(button("html-preview-safe","Safe preview",crate::html_policy::Mode::Safe)).child(button("html-preview-unsafe","Unsafe preview",crate::html_policy::Mode::Interactive))))
}

#[cfg(test)]mod tests{
    use super::*;
    const THREAD:&str="100000000000000001";
    fn runtime(html:bool)->rune::Runtime<State>{
        let mut s=crate::initial();s.demo=false;s.port=0;s.replay_mode=false;s.busy=false;s.cursor="fixture".into();s.thread=Some(THREAD.into());s.preview.open=true;s.preview.title=if html{"report.html"}else{"notes.txt"}.into();
        s.composer=crate::composer::Composer::new(true);s.draft_store=crate::draft_store::Store::new(true);
        s.preview.opener=format!("composer-{THREAD}");s.preview.text=Some("first\n<script>not_executed()</script>\nthird".into());s.preview.lines=s.preview.text.as_ref().unwrap().split('\n').map(str::to_owned).collect();
        if html{s.preview.html=s.preview.text.clone();}
        s.composer.drafts.insert(THREAD.into(),crate::composer::Draft{text:rune::TextEdit::new("Keep my unsent draft"),..Default::default()});
        let mut rt=rune::Runtime::new(s,crate::ui::view,(1440.0,940.0),rune::Env::new(true,1.0));rt.on_key=Some(crate::shell::input_key);rt.frame(0.0);rt
    }
    #[test]fn text_preview_uses_document_width_and_keeps_composer_mounted_inert(){
        let rt=runtime(false);let frame=rt.presented("attachment-preview-document").unwrap().0;
        assert_eq!(frame[0],530.0);assert!(frame[2]>850.0);assert!(rt.find("preview-line-number-2").is_some());
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some(&format!("composer-{THREAD}"))&&e.inert));
        assert!(rt.find("render-html-preview").is_none());assert!(rt.state.preview.renderer.is_none());
    }
    #[test]fn html_source_has_honest_isolated_preview_controls_and_never_auto_launches(){
        let rt=runtime(true);assert!(rt.find("render-html-preview").is_some());assert!(rt.find("preview-source").is_some());assert!(rt.find("download-preview").is_some());
        assert!(rt.state.preview.renderer.is_none());assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn escape_restores_exact_draft_and_ctrl_enter_cannot_submit_from_preview(){
        let mut rt=runtime(true);rt.key(rune::KeyEvent{key:rune::Key::Enter,mods:rune::Mods{cmd:true,..Default::default()}});rt.frame(0.0);
        assert!(rt.state.preview.open);assert!(rt.state.composer.outgoing.is_empty());
        rt.key(rune::Key::Escape.into());rt.frame(0.0);assert!(!rt.state.preview.open);assert!(rt.find("attachment-preview-document").is_none());
        assert_eq!(rt.state.composer.drafts[THREAD].text.text,"Keep my unsent draft");assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some(&format!("composer-{THREAD}"))&&e.focused));
    }
    #[test]fn truncation_warning_survives_renderer_status_changes(){
        let mut rt=runtime(true);rt.state.preview.text_characters=40_000;rt.state.preview.status="Isolated static HTML loaded".into();rt.frame(0.0);
        assert!(rt.find("preview-truncation").is_some());assert!(rt.state.preview.renderer.is_none());
    }
    fn click(rt:&mut rune::Runtime<State>,key:&str){let(x,y)=rt.find(key).unwrap();rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);}
    #[test]fn running_html_requires_explicit_per_attachment_consent_and_safe_is_focused(){
        let mut rt=runtime(true);rt.state.demo=true;click(&mut rt,"render-html-preview");
        assert!(rt.state.preview.html_mode.is_none());assert!(rt.state.preview.renderer.is_none());assert!(rt.state.preview.html_permission_open());
        assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("html-preview-safe")&&e.focused));
        click(&mut rt,"html-preview-unsafe");assert_eq!(rt.state.preview.html_mode,Some(crate::html_policy::Mode::Interactive));assert!(!rt.state.preview.html_permission_open());
        assert!(rt.state.composer.outgoing.is_empty());
        click(&mut rt,"preview-change-mode");assert_eq!(rt.state.preview.html_mode,Some(crate::html_policy::Mode::Safe));
        click(&mut rt,"preview-change-mode");assert!(rt.state.preview.html_permission_open());
    }
    #[test]fn escape_chooses_safe_and_stale_consent_cannot_enable_a_different_attachment(){
        let mut rt=runtime(true);rt.state.demo=true;click(&mut rt,"render-html-preview");rt.key(rune::Key::Escape.into());rt.frame(0.0);
        assert!(rt.state.preview.open);assert_eq!(rt.state.preview.html_mode,Some(crate::html_policy::Mode::Safe));
        attachments::request_html_permission(&mut rt.state,&mut Tx::default());rt.state.preview.close();
        rt.state.preview.open=true;rt.state.preview.html=Some("<script>different_attachment()</script>".into());
        attachments::choose_html_mode(&mut rt.state,crate::html_policy::Mode::Interactive,&mut Tx::default());
        assert!(rt.state.preview.html_mode.is_none());assert!(rt.state.preview.renderer.is_none());
    }
    #[test]fn trust_dialog_traps_focus_and_never_forwards_send_shortcuts(){
        let mut rt=runtime(true);rt.state.demo=true;click(&mut rt,"render-html-preview");
        for _ in 0..6{rt.key(rune::Key::Tab.into());rt.frame(0.0);assert!(rt.elements().iter().any(|e|e.focused&&e.path.contains("html-preview-permission")));}
        rt.key(rune::KeyEvent{key:rune::Key::Enter,mods:rune::Mods{cmd:true,..Default::default()}});rt.frame(0.0);
        assert!(rt.state.preview.html_permission_open());assert!(rt.state.preview.html_mode.is_none());assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn loading_embedded_preview_keeps_the_native_host_mountable(){
        let mut rt=runtime(true);rt.state.demo=true;click(&mut rt,"render-html-preview");click(&mut rt,"html-preview-safe");
        rt.frame(0.5);
        assert!(rt.state.preview.html_rendered);assert!(!rt.state.preview.html_ready);
        assert!(!rt.native_views().is_empty(),"the loading overlay must not fully occlude the native host needed to finish loading");
    }
}
