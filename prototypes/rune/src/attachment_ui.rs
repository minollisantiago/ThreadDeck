//! Electron attachment presentation. Byte access and mutation guards stay in the parent.
use super::*;
use crate::appearance::{self,Theme};
use rune::{Anim,Icon,Side,TextStyle};
#[path="attachment_pills.rs"] pub mod pills;

pub(super) fn skeleton(s: &State, name: &str, key: &str) -> El {
    let t = s.preferences.theme();
    crate::ui::loading::shape(s,s.transcript_reduced_motion.get(),4.0).key(key).role("status").label(format!("Loading {name}"))
        .absolute(0.0,0.0).w_full().h_full().center()
        .child(icon("Image", 28.0, t.subtle))
}

pub(super) fn icon(name:&str,size:f32,color:rune::Color)->El{
    macro_rules! glyph{($name:literal)=>{&Icon{name:concat!("attachment-",$name),view:24.0,body:include_str!(concat!("../assets/attachments/",$name,".svg"))}};}
    let glyph:&'static Icon=match name{
        "Trash2"=>glyph!("Trash2"),"RotateCcw"=>glyph!("RotateCcw"),
        "ArrowLeft"=>glyph!("ArrowLeft"),"Copy"=>glyph!("Copy"),"FileArchive"=>glyph!("FileArchive"),"FileCode2"=>glyph!("FileCode2"),"FileSpreadsheet"=>glyph!("FileSpreadsheet"),"FileText"=>glyph!("FileText"),"Check"=>glyph!("Check"),"CircleAlert"=>glyph!("CircleAlert"),"Download"=>glyph!("Download"),"Eye"=>glyph!("Eye"),"X"=>glyph!("X"),"Image"=>glyph!("Image"),"Play"=>glyph!("Play"),"CornerUpRight"=>glyph!("CornerUpRight"),_=>glyph!("File")};
    rune::icon(glyph,size).color(color).a11y_hidden()
}
fn file_icon(name:&str,preview:bool)->&'static str{
    let extension=name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if preview||["html","htm"].contains(&extension.as_str()){"FileCode2"}
    else if ["zip","tar","gz","7z","rar"].contains(&extension.as_str()){"FileArchive"}
    else if ["csv","tsv","xls","xlsx"].contains(&extension.as_str()){"FileSpreadsheet"}
    else if ["pdf","txt","md","json","yaml","yml","log"].contains(&extension.as_str()){"FileText"}else{"File"}
}
fn size_label(size:Option<u64>)->String{match size{None=>"—".into(),Some(n)if n<1024=>format!("{n} B"),Some(n)if n<1024*1024=>format!("{} KiB",n.div_ceil(1024)),Some(n)=>format!("{:.1} MiB",n as f64/1048576.0)}}
fn font(size:f32,weight:f32)->TextStyle{TextStyle::new(size,weight).lh(size*1.55).tracking(if size==11.0{0.4}else{0.0})}
fn action(s:&State,key:String,label:String,glyph:&str,disabled:bool,callback:impl Fn(&mut State,&mut Tx)+'static)->El{
    let t=s.preferences.theme();
    el().key(key).role("button").label(&label).help(label).help_side(Side::Top).help_delay(0.35).focusable(true).disabled(disabled).size(30.0,30.0).min_w(30.0).radius(6.0).center().hover_group()
        .hover_fill(t.hover).hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,3.0,t.ink).opacity(if disabled{0.45}else{1.0})
        .child(icon(glyph,15.0,t.muted).group_color(t.text).group_motion(Anim::INSTANT,Anim::INSTANT)).on_press(callback)
}
fn quiet_row(t:Theme,key:String,name:&str,size:Option<u64>,available:bool,preview:bool,open_file:Option<(String,Attachment)>)->El{
    let mut filename=text(name).font(font(11.0,500.0)).color(t.text).grow(1.0).min_w(0.0).truncate().help(name.to_owned()).help_side(Side::Top).help_delay(0.35).focusable(true).focus_ring(2.0,3.0,t.ink);
    if let Some((message,file))=open_file{filename=filename.role("button").label(format!("Preview {name}")).on_press(move|s:&mut State,_:&mut Tx|open(s,&message,&file));}
    row().key(key).role("group").label(name).w_full().max_w(430.0).min_h(44.0).pl(6.0).pr(7.0).py(7.0).gap(10.0).center_y().radius(24.0).fill(t.row)
        .child(el().size(30.0,30.0).radius(15.0).center().fill(t.accent.alpha(0.12))
            .child(icon(file_icon(name,preview),16.0,if available{t.ink}else{t.warning})))
        .child(el().grow(1.0).min_w(0.0).child(filename.max_w(266.0)))
        .child(text(size_label(size)).font(font(10.0,400.0)).color(t.muted))
}
fn download_action(s:&State,message:&str,file:&Attachment)->El{
    let message=message.to_owned();let file=file.clone();let label=format!("Download {}",file.filename);let disabled=s.downloads.busy;let large=file.size>50*1024*1024;
    action(s,format!("download-{}",file.id),label,"Download",disabled,move|s,tx|{
        if file.size>50*1024*1024{open_external(s,&message,&file,tx);}else{save(s,&message,&file,tx);}
    }).help(if large{"Download file in browser · native Save supports up to 50 MiB"}else{"Download file"})
}
fn download_chip(s:&State,message:&str,file:&Attachment)->El {
    let t=s.preferences.theme();
    let large=file.size>50*1024*1024;
    let message=message.to_owned();let file=file.clone();
    let hint=if large {"Download in browser"} else {"Download"};
    row().key(format!("download-{}",file.id)).role("button").label(format!("Download {}",file.filename))
        .help(format!("{hint} {} · {}",file.filename,size_label(Some(file.size)))).help_side(Side::Top).help_delay(0.35)
        .focusable(true).focus_ring(2.0,3.0,t.ink).disabled(s.downloads.busy)
        .min_w(0.0).shrink().max_w(320.0).h(38.0).pl(4.0).pr(14.0).gap(8.0).center_y().radius(19.0).fill(t.row).hover_fill(t.hover)
        .child(el().size(30.0,30.0).center().radius(15.0).fill(t.ground).child(icon(file_icon(&file.filename,false),16.0,t.ink)))
        .child(text(&file.filename).min_w(0.0).shrink().truncate().font(font(11.0,400.0)).color(t.text))
        .child(icon("Download",14.0,t.muted))
        .on_press(move|s:&mut State,tx:&mut Tx|if large {open_external(s,&message,&file,tx)} else {save(s,&message,&file,tx)})
}
pub fn card(s:&State,message:&str,file:&Attachment)->El{
    if let Some(mode)=video::mode(file){
        let mut actions=row().gap(2.0).center_y();
        let active=s.preview.video.as_ref().filter(|p|p.matches(message,file));
        if file.size<=crate::html_preview::LIMIT as u64 {
            if active.is_none(){return image_card(s,message,file);}
            let id=message.to_owned();let clip=file.clone();
            actions=actions.child(action(s,format!("play-video-{}",file.id),format!("Close video {}",file.filename),"X",false,move|s,tx|video::toggle(s,&id,&clip,mode,tx)));
        }
        let header=quiet_row(s.preferences.theme(),format!("attachment-card-{}",file.id),&file.filename,(file.size>0).then_some(file.size),true,false,None).child(actions.child(download_action(s,message,file)));
        return if let Some(player)=active {col().w_full().gap(6.0).child(header).child(player.view(s,&file.filename))}else{header};
    }
    if is_image(file){return image_card(s,message,file);}
    if crate::audio_playback::mime(&file.filename,file.content_type.as_deref()).is_some(){return audio_card(s,message,file);}
    let t=s.preferences.theme();let html=crate::html_preview::is_html(&file.filename);
    if html { return html_card(s,message,file); }
    if !document_type(file) || file.filename.to_ascii_lowercase().ends_with(".csv") { return download_chip(s,message,file); }
    let id=message.to_owned();let doc=file.clone();
    let actions=row().gap(2.0).center_y().child(action(s,format!("preview-{}",file.id),"Preview text".into(),"Eye",false,move|s,_|open(s,&id,&doc)));
    quiet_row(t,format!("attachment-card-{}",file.id),&file.filename,Some(file.size),true,false,Some((message.into(),file.clone()))).child(actions.child(download_action(s,message,file)))
}
fn html_card(s:&State,message:&str,file:&Attachment)->El {
    let t=s.preferences.theme();
    let page=s.thumbnails.items.get(&file.id).and_then(|item|item.page.as_ref());
    let title=page.map(|p|&p.title).filter(|title|!title.is_empty()).unwrap_or(&file.filename);
    let mut sheet=col().w_full().h(152.0).padding(18.0).gap(10.0).fill(t.ground).radius(8.0).clip_rounded(8.0)
        .child(text(title).w_full().truncate().font(font(14.0,600.0)).color(t.text));
    if let Some(page)=page.filter(|p|!p.excerpt.is_empty()) {
        sheet=sheet.child(text(&page.excerpt).w_full().wrap().color(t.muted).font(font(11.0,400.0)));
    } else {
        for _ in 0..6 { sheet=sheet.child(el().w_full().h(5.0).fill(t.row)); }
    }
    let id=message.to_owned();let attachment=file.clone();
    let cover=el().key(format!("preview-{}",file.id)).role("button").label("Preview HTML").focusable(true).focus_ring(2.0,-2.0,t.ink)
        .w_full().h(168.0).fill(t.surface).child(el().w_full().px(22.0).pt(16.0).child(sheet))
        .child(el().absolute(0.0,0.0).w_full().h_full().center().a11y_hidden()
            .child(el().size(51.0,51.0).radius(25.5).center().fill(appearance::hex("#14141b").alpha(0.89)).border(1.5,t.accent).child(icon("Eye",22.0,t.accent))))
        .on_press(move|s:&mut State,_:&mut Tx|open(s,&id,&attachment));
    let id=message.to_owned();let attachment=file.clone();
    let cover=cover.on_visible(move|s:&mut State,visible,tx|{if visible{request_thumbnail(s,&id,&attachment);tx.request_poll();}});
    col().key(format!("attachment-card-{}",file.id)).w_full().max_w(430.0).radius(16.0).clip_rounded(16.0).fill(t.row)
        .child(cover).child(quiet_row(t,format!("html-caption-{}",file.id),&file.filename,Some(file.size),true,true,None).child(download_action(s,message,file)))
}
fn image_card(s:&State,message:&str,file:&Attachment)->El{
    let video=video::mode(file);
    let t=s.preferences.theme();let thumb=s.thumbnails.items.get(&file.id);
    let image=thumb.and_then(|item|item.image.as_ref()).filter(|image|image.size().is_some()&&image.error().is_none());
    // Reserve the same box for the placeholder and pixels. Fit uses the
    // decoded aspect ratio without reflowing later messages on completion.
    let ratio=file.width.zip(file.height).filter(|&(w,h)|w>0&&h>0).map_or(1.6,|(w,h)|w as f32/h as f32);
    let mut picture=el().role("button").focusable(true).w_full().aspect_ratio(ratio).max_h(280.0).center().focus_ring(2.0,-2.0,t.ink);
    if let Some(image)=image{picture=picture.child(el().key(format!("inline-image-{}",file.id)).role("img").label(&file.filename).w_full().h_full().pixels_fit(image.pixels(),rune::SurfaceFit::Fit));}
    else {
        let error = thumb.and_then(|item|item.error.as_deref())
            .or_else(|| (file.size > 10*1024*1024).then_some("Preview exceeds 10 MiB"))
            .or_else(|| (thumb.is_none() && s.thumbnails.items.len() >= 32).then_some("Preview cache full"));
        picture = if video.is_some() && error.is_some(){picture.fill(t.row)}else if let Some(error) = error {
            picture.fill(t.row).child(text(error).role("status").font(font(11.0,400.0)).color(t.muted).wrap())
        } else { picture.child(skeleton(s, &file.filename, &format!("inline-loading-{}",file.id))) };
    }
    let id=message.to_owned();let attachment=file.clone();
    picture=if let Some(mode)=video {
        picture.key(format!("play-video-{}",file.id)).label(format!("Play {}",file.filename))
            .disabled(s.demo||s.replay_mode||crate::audio_recording::capturing(s))
            .child(el().absolute(0.0,0.0).w_full().h_full().center().a11y_hidden()
                .child(el().size(51.0,51.0).radius(25.5).center().pl(3.0).fill(appearance::hex("#14141b").alpha(0.89)).border(1.5,t.accent).child(icon("Play",22.0,t.accent))))
            .on_press(move|s:&mut State,tx:&mut Tx|video::toggle(s,&id,&attachment,mode,tx))
    }else{
        picture.key(format!("preview-{}",file.id)).label(format!("Enlarge {}",file.filename)).on_press(move|s:&mut State,_:&mut Tx|open(s,&id,&attachment))
    };
    let id=message.to_owned();let attachment=file.clone();picture=picture.on_visible(move|s:&mut State,visible,tx|{if visible{request_thumbnail(s,&id,&attachment);tx.request_poll();}});
    let id=message.to_owned();let attachment=file.clone();
    col().key(format!("attachment-card-{}",file.id)).w_full().max_w(420.0).padding(1.0).radius(15.0).clip_rounded(15.0).fill(t.surface).border(1.0,t.rule)
        .child(picture).child(row().w_full().padding(12.0).gap(12.0).center_y()
            .child(text(&file.filename).font(font(11.0,400.0)).color(t.muted).grow(1.0).min_w(0.0).truncate().help(file.filename.clone()))
            .child(el().key(format!("download-{}",file.id)).role("button").label(format!("Download {}",file.filename)).focusable(true).focus_ring(2.0,3.0,t.ink).disabled(s.downloads.busy)
                .child(text("Download").font(font(11.0,400.0)).color(t.ink)).on_press(move|s:&mut State,tx:&mut Tx|{if attachment.size>50*1024*1024{open_external(s,&id,&attachment,tx);}else{save(s,&id,&attachment,tx);}})))
}
fn waveform(value:Option<&str>)->Vec<f32>{
    let Some(value)=value.filter(|value|value.len()<=344)else{return vec![];};let mut bits=0u32;let mut count=0;let mut out=vec![];
    for c in value.bytes(){if c==b'='{break;}let value=match c{b'A'..=b'Z'=>c-b'A',b'a'..=b'z'=>c-b'a'+26,b'0'..=b'9'=>c-b'0'+52,b'+'=>62,b'/'=>63,_=>return vec![]};bits=(bits<<6)|value as u32;count+=6;if count>=8{count-=8;out.push(((bits>>count)&255)as f32/255.0);if out.len()==256{break;}}}out
}
fn audio_card(s:&State,message:&str,file:&Attachment)->El{
    let peaks=waveform(file.waveform.as_deref());let mut forward=el();
    if s.controls.supports("audio-prompt"){let id=message.to_owned();let attachment=file.clone();forward=action(s,format!("forward-audio-{}",file.id),"Use as prompt".into(),"CornerUpRight",!crate::composer::can_forward_audio(s,message,file),move|s,_|crate::composer::forward_audio(s,&id,&attachment)).size(24.0,28.0).min_w(24.0);}
    let key=crate::inline_audio::published_key(message,file);let id=message.to_owned();let attachment=file.clone();
    col().key(format!("attachment-card-{}",file.id)).role("group").label(format!("Audio: {}",file.filename)).w_full().max_w(430.0).gap(4.0)
        .child(crate::inline_audio::player(s,&key,&file.filename,file.duration_secs.filter(|n|n.is_finite()&&*n>0.0).unwrap_or(0.0),&peaks,forward,move|s,_|crate::inline_audio::play_published(s,&id,&attachment)))
        .child(row().w_full().child(el().grow(1.0)).child(download_action(s,message,file)))
}
pub fn image_dialog(s:&State,viewport:(f32,f32))->El{
    let t=s.preferences.theme();let ready=s.preview.image.as_ref().filter(|image|image.size().is_some()&&image.error().is_none());
    let [width,height]=ready.and_then(Image::size).map(|[w,h]|[w as f32,h as f32]).unwrap_or([800.0,500.0]);
    let max_w=(viewport.0*0.9).min(viewport.0*0.96-38.0).max(1.0);let max_h=(viewport.1*0.8).min(viewport.1*0.94-64.0).max(1.0);
    let scale=(max_w/width.max(1.0)).min(max_h/height.max(1.0)).min(1.0);
    let(w,h)=if ready.is_some(){(width*scale,height*scale)}else{((viewport.0*0.8).min(800.0),(viewport.1*0.65).min(500.0))};
    let surface=el().key("preview-image").role("img").label(&s.preview.title).size(w,h).center();
    let surface=if let Some(image)=ready{surface.pixels_fit(image.pixels(),rune::SurfaceFit::Fit)}
        else if s.preview.image_pending { surface.child(skeleton(s, &s.preview.title, "lightbox-loading")) }
        else{surface.fill(t.row).child(text(s.preview.image.as_ref().and_then(Image::error).map(|e|e.to_string()).unwrap_or_else(||s.preview.status.clone())).role("status").font(font(11.0,400.0)).color(t.muted).padding(16.0).wrap())};
    let panel=col().key("attachment-preview").w(w+38.0).px(19.0).pt(45.0).pb(19.0).radius(12.0).fill(t.surface).border(1.0,t.rule).frame_motion(Anim::INSTANT)
        .child(el().key("close-preview").role("button").label("Close image").focusable(true).pin(None,Some(15.0),Some(11.0),None).h(24.0).px(4.0).center().focus_ring(2.0,3.0,t.ink)
            .child(text("Close image").font(font(12.0,400.0)).color(t.text)).on_press(|s:&mut State|s.preview.close()))
        .child(surface);
    el().key("attachment-preview-dialog").role("dialog").label(&s.preview.title).absolute(0.0,0.0).w_full().h_full().center().fill(rune::Color::BLACK.alpha(11.0/15.0)).focus_return(s.preview.opener.clone())
        .modal_tx(true,|s:&mut State,_|s.preview.close()).on_mount(|_:&mut State,tx:&mut Tx|tx.focus("close-preview",true)).child(panel)
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn attachment_sizes_follow_the_source_units(){assert_eq!(size_label(None),"—");assert_eq!(size_label(Some(0)),"0 B");assert_eq!(size_label(Some(1025)),"2 KiB");assert_eq!(size_label(Some(1048576)),"1.0 MiB");}
    #[test]fn absent_waveforms_never_invent_audio_evidence(){assert!(waveform(None).is_empty());assert!(waveform(Some("<script>")).is_empty());assert_eq!(waveform(Some("AP8=")),vec![0.0,1.0]);}
    #[test]fn text_and_html_rows_expose_preview_without_automatically_opening(){
        for name in ["notes.txt","report.HTML","example.rs"]{
            let mut s=crate::initial();s.demo=true;
            let file:Attachment=serde_json::from_value(serde_json::json!({"id":"100000000000000501","filename":name,"size":25})).unwrap();
            s.preview.file=Some(("100000000000000099".into(),file));
            let mut rt=rune::Runtime::new(s,|s,_|card(s,"100000000000000099",&s.preview.file.as_ref().unwrap().1),(800.0,120.0),rune::Env::new(true,1.0));rt.frame(0.0);
            assert!(rt.find("preview-100000000000000501").is_some(),"{name}");assert!(!rt.state.preview.open);
        }
    }
    #[test]fn display_size_persists_locally_but_does_not_change_submission_wire_shape(){
        let file:crate::composer::File=serde_json::from_value(serde_json::json!({"id":"fixture","name":"notes.txt","size":1025})).unwrap();
        assert_eq!(file.size,Some(1025));assert_eq!(serde_json::to_value(&file).unwrap()["size"],1025);
        assert_eq!(file.submission(),serde_json::json!({"id":"fixture","name":"notes.txt"}));
    }
}
