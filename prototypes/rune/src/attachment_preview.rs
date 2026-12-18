//! Native document preview. Rendering remains an explicit, isolated companion.
use crate::{State,attachments,dialogs};
use rune::{El,GrowthSpec,ScrollSpec,TextStyle,Tx,col,el,row,text};
pub fn close(s:&mut State,tx:&mut Tx){let opener=s.preview.opener.clone();s.preview.close();tx.focus(opener,true);}
pub fn input_key(s:&mut State,event:&rune::KeyEvent,tx:&mut Tx)->bool{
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
        toolbar=toolbar.child(control(s,"preview-source","Source","FileCode2",|s,tx|{s.preview.renderer=None;tx.focus("preview-source-scroll",true);}).checked(p.renderer.is_none()))
            .child(control(s,"render-html-preview",if p.renderer.is_some(){"Preview open"}else{"Preview ↗"},"Eye",attachments::render_html).help("Open isolated static HTML in a separate window · no scripts or network").disabled(p.renderer.is_some()));
    }
    toolbar=toolbar.child(control(s,"copy-preview",if p.copying{"Copying…"}else if p.text_characters>32_000{"Copy preview"}else{"Copy"},"Copy",attachments::copy_preview).disabled(p.copying||p.text.is_none()))
        .child(control(s,"download-preview",if s.downloads.busy{"Saving…"}else{"Download"},"Download",attachments::save_preview).disabled(s.downloads.busy||p.file.as_ref().is_none_or(|(_,f)|f.size>50*1024*1024)));
    let mut body=col().key("attachment-preview").role("region").label(format!("Preview {}",p.title)).w_full().grow(1.0).min_h(0.0).child(toolbar)
        .on_mount(|_:&mut State,tx:&mut Tx|tx.focus("close-preview",true));
    if p.text.is_some(){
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
    if p.html.is_some(){foot=foot.child(text("Static sandbox · no scripts or network · HTML renders in a separate isolated window").font(dialogs::font(10.0)).color(t.subtle).w_full().wrap());}
    if p.text_characters>32_000{foot=foot.child(text(format!("Source truncated: first 32,000 of {} characters · Copy copies only this preview. Download saves the full file.",p.text_characters)).key("preview-truncation").role("status").font(dialogs::font(10.0)).color(t.warning).w_full().wrap());}
    if let Some(status)=&p.copy_status{foot=foot.child(text(status).key("preview-copy-status").role("status").font(dialogs::font(10.0)).color(t.muted).w_full().wrap());}
    if let Some(status)=s.downloads.error.as_ref().or(s.downloads.status.as_ref()){foot=foot.child(text(status).role(if s.downloads.error.is_some(){"alert"}else{"status"}).font(dialogs::font(10.0)).color(if s.downloads.error.is_some(){t.danger}else{t.muted}).w_full().wrap());}
    body.child(foot)
}

#[cfg(test)]mod tests{
    use super::*;
    const THREAD:&str="100000000000000001";
    fn runtime(html:bool)->rune::Runtime<State>{
        let mut s=crate::initial();s.demo=false;s.port=0;s.replay_mode=false;s.busy=false;s.cursor="fixture".into();s.thread=Some(THREAD.into());s.preview.open=true;s.preview.title=if html{"report.html"}else{"notes.txt"}.into();
        s.composer=crate::composer::Composer::new(true);s.draft_store=crate::draft_store::Store::new(true);
        s.preview.opener=format!("composer-{THREAD}");s.preview.text=Some("first\n<script>not_executed()</script>\nthird".into());s.preview.lines=s.preview.text.as_ref().unwrap().split('\n').map(str::to_owned).collect();
        if html{s.preview.html=s.preview.text.clone();}
        s.composer.drafts.insert(THREAD.into(),crate::composer::Draft{text:rune::TextEdit::new("Keep my unsent draft"),files:vec![]});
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
}
