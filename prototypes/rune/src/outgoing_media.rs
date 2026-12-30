//! Read-only previews between submission and the matching published message.
use super::*;
use crate::{client::Message, composer::Outgoing, inline_audio};
use rune::{Beat, Sequence};

#[derive(Default)]
pub struct Media {
    pub recordings: HashMap<String, (f64, Vec<f32>)>,
    width: f32,
    gallery: Option<(String, usize)>,
    hover: Option<(String, usize)>,
}

impl Media {
    pub fn dismiss_stale(&mut self, visible: impl Fn(&str) -> bool) -> bool {
        let mut changed = false;
        for state in [&mut self.gallery, &mut self.hover] {
            if state.as_ref().is_some_and(|(id, _)| !visible(id)) {
                *state = None;
                changed = true;
            }
        }
        changed
    }
    fn open(&mut self, id: &str, index: usize) {
        self.hover = None;
        self.gallery = Some((id.into(), index));
    }
}

pub fn published(item: &Outgoing, messages: &[Message]) -> bool {
    item.state == "submitted" && !item.message_ids.is_empty()
        && item.message_ids.iter().all(|id| messages.iter().any(|m| &m.id == id))
}

pub fn append(s: &State, item: &Outgoing, mut body: El) -> El {
    let media = &s.composer.pills.outgoing;
    let mut images = Vec::new();
    for file in &item.files {
        if matches!(file.name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str(),
            "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "avif" | "svg") {
            images.push(file);
        } else if file.audio_prompt || media.recordings.contains_key(&file.id) {
            body = body.child(audio(s, item, file));
        } else {
            body = body.child(text(format!("Attached: {}", file.name)).font(font(11.0,400.0)).color(s.preferences.theme().muted).w_full().wrap());
        }
    }
    if !images.is_empty() { body = body.child(strip(s, &item.id, &images)); }
    body
}

fn audio(s: &State, item: &Outgoing, file: &File) -> El {
    let t = s.preferences.theme();
    let meter = s.composer.pills.outgoing.recordings.get(&file.id);
    let (duration, peaks) = meter.map_or((0.0, &[][..]), |(time, levels)| (*time, levels.as_slice()));
    let clock = if meter.is_some() { inline_audio::clock(duration) } else { "–:––".into() };
    let attention = matches!(item.state.as_str(), "unknown" | "failed");
    let mut ring = el().absolute(0.0,0.0).size(30.0,30.0).radius(15.0)
        .border_sides([1.5,1.5,0.0,0.0],t.ink);
    if !attention && item.state != "submitted" && s.window_visible && !s.transcript_reduced_motion.get() {
        const SPIN: &[Beat] = &[Beat::new(0.0), Beat::new(1.4).rotate(std::f32::consts::TAU).easing(rune::Easing::LINEAR)];
        ring = ring.sequence(Sequence::new(SPIN).repeating());
    }
    let glyph = if attention { icon("CircleAlert",16.0,t.danger) } else { inline_audio::icon("ArrowUp",16.0,t.ink) };
    row().key(format!("sending-{}-{}",item.id,file.id)).role("img").label(format!("Audio recording · {clock}"))
        .w_full().max_w(430.0).min_h(44.0).pl(6.0).pr(10.0).py(6.0).gap(10.0).center_y().radius(24.0).fill(t.row)
        .child(el().size(30.0,30.0).radius(15.0).center().fill(t.accent.alpha(0.13)).child(ring).child(glyph))
        .child(el().grow(1.0).min_w(0.0).h(32.0).child(inline_audio::sending_wave(s,peaks,duration)))
        .child(text(clock).font(font(11.0,400.0)).color(t.muted).min_w(30.0))
        .child(el().size(34.0,17.0).center().radius(4.0).fill(t.muted.alpha(0.1)).opacity(0.42).child(text("1×").font(font(10.0,400.0)).color(t.muted)))
        .child(el().size(24.0,28.0).center().child(inline_audio::icon("Volume2",18.0,t.muted.alpha(0.42))))
        .child(el().size(24.0,28.0).center().child(icon("CornerUpRight",16.0,t.muted.alpha(0.42))))
}

fn picture(s: &State, file: &File, frame: El) -> El {
    if let Some(image) = s.composer.pills.image(file) { frame.pixels_fit(image.pixels(), SurfaceFit::Fit) }
    else { frame.center().child(icon("Image",17.0,s.preferences.theme().muted)) }
}

fn strip(s: &State, id: &str, files: &[&File]) -> El {
    let t = s.preferences.theme();
    let media = &s.composer.pills.outgoing;
    let visible = capacity(media.width, files.len(), false);
    let mut strip = row().key(format!("out-images-{id}")).w_full().h(38.0).gap(8.0).center_y()
        .on_layout_tx(|s: &mut State,[_,_,w,_],tx| {
            let pills = &mut s.composer.pills;
            if (pills.outgoing.width - w).abs() > 0.1 {
                pills.outgoing.width = w;
                pills.resized = true;
                tx.request_poll();
            }
        });
    for (i,file) in files.iter().take(visible).enumerate() {
        let owner = id.to_owned();
        let hover = owner.clone();
        strip = strip.child(button(s,&format!("out-pill-{id}-{i}"),&file.name)
            .min_w(0.0).shrink().max_w(156.0).pl(4.0).pr(12.0).gap(8.0).fill(t.row)
            .child(picture(s,file,el().size(30.0,30.0).min_w(30.0).radius(15.0)))
            .child(text(&file.name).min_w(0.0).shrink().truncate().font(font(11.0,400.0)).color(t.text))
            .on_hover_change(move |s: &mut State,inside,_| {
                let media = &mut s.composer.pills.outgoing;
                if inside { media.hover = Some((hover.clone(),i)); }
                else if media.hover.as_ref().is_some_and(|(key,index)| key == &hover && *index == i) { media.hover = None; }
            })
            .on_press(move |s: &mut State| s.composer.pills.outgoing.open(&owner,i)));
    }
    if visible < files.len() {
        let owner = id.to_owned();
        strip = strip.child(button(s,&format!("out-more-{id}"),&format!("View all {} images",files.len())).w(48.0).fill(t.row)
            .child(text(format!("+{}",files.len()-visible)).font(font(11.0,500.0)).color(t.text))
            .on_press(move |s: &mut State| s.composer.pills.outgoing.open(&owner,visible)));
    }
    if let Some((_,i)) = media.gallery.as_ref().filter(|(key,i)| key == id && *i < files.len()) {
        strip = strip.child(gallery(s,id,files,*i));
    } else if let Some((_,i)) = media.hover.as_ref().filter(|(key,i)| key == id && *i < visible) {
        strip = strip.child(col().key(format!("out-preview-{id}")).role("tooltip").w(288.0).padding(10.0).gap(6.0).radius(10.0)
            .fill(t.surface).border(1.0,t.rule).anchored_fit(format!("out-pill-{id}-{i}"),Side::Top,Align::Start,8.0)
            .child(picture(s,files[*i],el().w_full().h(168.0)))
            .child(text(&files[*i].name).font(font(11.0,400.0)).color(t.text).w_full().wrap()));
    }
    strip
}

fn gallery(s: &State, id: &str, files: &[&File], selected: usize) -> El {
    let t = s.preferences.theme();
    let close = |s: &mut State,_: &mut Tx| s.composer.pills.outgoing.gallery = None;
    let mut list = row().w_full().gap(6.0).flex_wrap();
    for (i,file) in files.iter().enumerate() {
        let owner = id.to_owned();
        list = list.child(button(s,&format!("out-thumbnail-{id}-{i}"),&file.name).w(66.0).padding(0.0).radius(8.0)
            .border(1.0,if i == selected {t.accent} else {t.rule})
            .child(picture(s,file,el().size(62.0,36.0).radius(7.0)))
            .on_press(move |s: &mut State| s.composer.pills.outgoing.open(&owner,i)));
    }
    col().key(format!("out-gallery-{id}")).role("dialog").label("Outgoing images").w(390.0).padding(12.0).gap(10.0)
        .fill(t.surface).border(1.0,t.rule).radius(14.0).shadow(12.0,32.0,rune::Color::BLACK.alpha(0.3))
        .anchored_fit(format!("out-images-{id}"),Side::Top,Align::Start,8.0).anchored_margin(10.0)
        .focus_return(format!("out-pill-{id}-0")).modal_tx(true,close)
        .on_mount(|_: &mut State,tx: &mut Tx| tx.focus("out-gallery-close",true))
        .child(row().w_full().center_y().child(text(format!("Images · {} / {}",selected+1,files.len())).grow(1.0).font(font(12.0,500.0)).color(t.text))
            .child(action(s,"out-gallery-close".into(),"Close preview".into(),"X",false,close)))
        .child(picture(s,files[selected],el().w_full().h(190.0)))
        .child(text(&files[selected].name).font(font(11.0,400.0)).color(t.text).w_full().wrap())
        .child(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_media_uses_read_only_controls_and_preserves_the_next_draft() {
        let mut s = crate::initial();
        s.demo = true;
        s.composer = crate::composer::Composer::new(true);
        let owner = "100000000000000001";
        s.thread = Some(owner.into());
        s.composer.drafts.entry(owner.into()).or_default().text = rune::TextEdit::new("Next draft");
        let files = (0..10).map(|i| File { id: i.to_string(), name: if i == 0 { "voice.webm".into() } else { format!("image-{i}.png") }, size: Some(1024), available: true, audio_prompt: i == 0 }).collect();
        s.composer.outgoing.push(Outgoing { id: "msg".into(), thread: owner.into(), text: String::new(), files, delivery: "send".into(), state: "accepted".into(), error: None, message_ids: vec![], created_thread: None, created_session: None });
        s.composer.pills.outgoing.width = 740.0;
        s.composer.pills.outgoing.recordings.insert("0".into(), (55.0,vec![0.3,0.8]));
        let mut rt = rune::Runtime::new(s, |s,_| col().w_full().h_full().justify_end().child(crate::compose_ui::outgoing(s)), (880.0,740.0),rune::Env::new(true,1.0));
        rt.frame(0.0);
        assert_eq!(rt.presented("sending-msg-0").unwrap().0[3],44.0);
        assert!(rt.find("out-pill-msg-3").is_some());
        assert!(rt.find("out-pill-msg-4").is_none());
        for key in ["out-more-msg", "out-thumbnail-msg-8", "out-gallery-close"] {
            let (x,y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
            rt.pointer_down(x,y); rt.pointer_up(x,y); rt.frame(0.0);
        }
        assert!(rt.state.composer.pills.outgoing.gallery.is_none());
        assert_eq!(rt.state.composer.drafts[owner].text.text, "Next draft");
        assert_eq!(rt.state.composer.outgoing[0].files.len(), 10);
    }
}
