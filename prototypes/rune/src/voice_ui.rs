//! W2 Aurora and H3 voice-to-text in the H4 border slot. Presentation only.
use crate::State;
use rune::{El, ElementShader, Image, ImageCache, ImageFilter, TextStyle, el, row, text};

#[derive(Default)]
pub struct Visuals { animated: Option<Image>, still: Option<Image>, sample_time: f32 }
impl Visuals {
    pub fn sample(&mut self, now:f64) { self.sample_time=now as f32; }
    pub fn load(&mut self, cache: &ImageCache) {
        self.animated = Some(cache.load(include_bytes!("../assets/voice-ui/hush-transcribing.apng") as &[u8]));
        self.still = Some(cache.load(include_bytes!("../assets/voice-ui/hush-transcribing.png") as &[u8]));
    }
}
pub fn transcribing(s: &State) -> bool {
    s.draft_key().is_some_and(|thread| s.composer.outgoing.iter().any(|item| &item.thread == thread && item.state == "transcribing"))
}
pub fn badge(s: &State) -> El {
    let t = s.preferences.theme();
    let image = if s.transcript_reduced_motion.get() { &s.voice_ui.still } else { &s.voice_ui.animated };
    let mut sprite = el().size(48.0,26.0).a11y_hidden();
    if let Some(image) = image { sprite = sprite.pixels(image.pixels()).image_filter(ImageFilter::Nearest); }
    let small=crate::responsive::small(s);
    let mut status=row().key("hush-transcription").role("status").label("Kimaki is transcribing your audio")
        .pin(None,Some(-16.0),Some(17.0),None).h(30.0).px(10.0).gap(if small{5.0}else{9.0}).center_y().radius(9.0)
        .fill(crate::appearance::mix(t.accent,t.surface,0.10)).border(1.0,crate::appearance::mix(t.accent,t.rule,0.35))
        .child(sprite);
    let font=TextStyle::new(if small{10.0}else{11.0},400.0).lh(17.05);
    if !small {status=status.child(text("Kimaki").font(font).color(t.ink));}
    status.child(text("transcribing…").font(font).color(t.text))
}
fn amplitude(peaks:&[f32])->f32 {
    let recent=&peaks[peaks.len().saturating_sub(3)..];
    (3.0*recent.iter().sum::<f32>()/recent.len().max(1) as f32).clamp(0.0,1.0).sqrt()
}
pub fn ribbon(s: &State) -> El {
    let live = &s.composer.recording.live;
    let reduced=s.transcript_reduced_motion.get();
    let animate=!reduced && s.window_visible && live.state=="recording";
    let previous=amplitude(&live.peaks[..live.peaks.len().saturating_sub(1)]);
    el().key("recording-aurora").h(44.0).w_full().a11y_hidden().shader(ElementShader::new(include_str!("voice_aurora.wgsl"))
        .clock(animate).uniform_f32(amplitude(&live.peaks)).uniform_f32(if reduced{0.0}else{live.time as f32})
        .uniform_f32(if s.preferences.mode == crate::appearance::Mode::Light { 0.62 } else { 1.0 })
        .uniform_f32(previous).uniform_f32(s.voice_ui.sample_time).uniform_f32(if animate{1.0}else{0.0}))
}

#[cfg(test)]
mod tests {
    use super::*;
    // Opt-in synthetic GPU evidence; never opens a device or dispatches a prompt.
    #[test] #[ignore]
    fn voice_gpu_preview() {
        let output = std::env::var("THREADDECK_VOICE_SNAPSHOT").expect("set snapshot path");
        let mut spec = rune::AppSpec::new("Voice pairing",(700.0,340.0),|| {
            let mut s = crate::initial();
            s.demo = false; s.replay_mode = false; s.thread = Some("1580548865910898688".into());
            s.composer = crate::composer::Composer::new(true);
            s.composer.drafts.insert(s.thread.clone().unwrap(),crate::composer::Draft::default());
            s.composer.outgoing.push(crate::composer::Outgoing { id:"fixture".into(),thread:s.thread.clone().unwrap(),text:String::new(),files:vec![],delivery:"send".into(),state:"transcribing".into(),error:None,message_ids:vec![],created_thread:None,created_session:None });
            s.composer.recording.live.peaks = vec![0.65;8]; s.composer.recording.live.time = 12.3;
            s
        },|s:&State,_|rune::col().w_full().h_full().padding(24.0).gap(30.0).fill(s.preferences.theme().ground)
            .child(ribbon(s)).child(crate::compose_ui::view(s)));
        spec.fonts = &[include_bytes!("../../../public/fonts/JetBrainsMono-Regular.woff2")];
        spec.families = ("JetBrains Mono","JetBrains Mono");
        spec.setup = Some(|s,waker|s.voice_ui.load(&ImageCache::new(waker)));
        rune::App::new(spec).srgb_blend(true).args(vec!["--snap".into(),output,"--at".into(),"0.4".into(),"--fps".into(),"10".into()]).run();
    }
    #[test]
    fn transcription_is_scoped_to_the_current_draft_and_preserves_composer_geometry() {
        for expanded in [false,true] {
            for width in [420.0,1000.0] {
                let mut s = crate::initial();
                s.demo = false; s.replay_mode = false; s.thread = Some("1580548865910898688".into());
                s.composer = crate::composer::Composer::new(true); s.composer.expanded = expanded;
                let thread = s.thread.clone().unwrap();
                s.composer.drafts.insert(thread.clone(),crate::composer::Draft { text: rune::TextEdit::new("Keep this draft"),..Default::default() });
                s.composer.outgoing.push(crate::composer::Outgoing { id:"fixture".into(),thread:thread.clone(),text:String::new(),files:vec![],delivery:"send".into(),state:"dispatching".into(),error:None,message_ids:vec![],created_thread:None,created_session:None });
                let mut rt = rune::Runtime::new(s,|s:&State,_|crate::compose_ui::view(s),(width,600.0),rune::Env::new(true,1.0));
                rt.frame(0.0);
                let before = [rt.find("composer-box"),rt.find("composer-tools"),rt.find("send-message")];
                assert!(before.iter().all(Option::is_some));
                assert!(rt.find("hush-transcription").is_none());
                rt.update(|s,_|s.composer.outgoing[0].state="transcribing".into()); rt.frame(0.0);
                assert!(transcribing(&rt.state)); assert!(rt.find("hush-transcription").is_some());
                assert_eq!(before,[rt.find("composer-box"),rt.find("composer-tools"),rt.find("send-message")]);
                assert_eq!(rt.state.composer.drafts[&thread].text.text,"Keep this draft");
                rt.update(|s,_|s.composer.outgoing[0].thread="other".into()); rt.frame(0.0);
                assert!(!transcribing(&rt.state)); assert!(rt.find("hush-transcription").is_none());
                rt.update(|s,_|{s.composer.outgoing[0].thread=thread.clone();s.composer.outgoing[0].state="failed".into();}); rt.frame(0.0);
                assert!(rt.find("hush-transcription").is_none());
            }
        }
    }
}
