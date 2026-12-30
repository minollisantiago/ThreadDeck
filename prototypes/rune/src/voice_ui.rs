//! Aurora and the shared transcription/agent border badge. Presentation only.
use crate::State;
use rune::{El, ElementShader, Image, ImageCache, ImageFilter, TextStyle, el, row, text};

struct Sprite { animated: Image, still: Image }

#[derive(Default)]
pub struct Visuals {
    transcribing: Option<Sprite>, working: Option<Sprite>, error: Option<Sprite>,
    at: f64, phase_time: f64, running: bool, level: f32, target: f32,
}
impl Visuals {
    pub fn sample(&mut self, now: f64, state: &str, peaks: &[f32]) {
        // Recorder timestamps describe captured audio, not frame times. Carry
        // forward the GPU's phase and 55 ms envelope on each meter update.
        let dt = (now - self.at).max(0.0);
        if self.running { self.phase_time = (self.phase_time + dt) % 4.0; }
        if !matches!(state, "recording" | "paused") { self.phase_time = 0.0; }
        let target = amplitude(peaks);
        self.level = if self.running && state == "recording" {
            self.target + (self.level - self.target) * (-dt as f32 / 0.055).exp()
        } else { target };
        self.target = target;
        self.at = now;
        self.running = state == "recording";
    }
    pub fn load(&mut self, cache: &ImageCache) {
        self.transcribing = Some(Sprite {
            animated: cache.load(include_bytes!("../assets/voice-ui/hush-transcribing.apng") as &[u8]),
            still: cache.load(include_bytes!("../assets/voice-ui/hush-transcribing.png") as &[u8]),
        });
        self.working = Some(Sprite {
            animated: cache.load(include_bytes!("../assets/voice-ui/hush-working.apng") as &[u8]),
            still: cache.load(include_bytes!("../assets/voice-ui/hush-working.png") as &[u8]),
        });
        self.error = Some(Sprite {
            animated: cache.load(include_bytes!("../assets/voice-ui/hush-error.apng") as &[u8]),
            still: cache.load(include_bytes!("../assets/voice-ui/hush-error.png") as &[u8]),
        });
    }
}
fn transcribing(s: &State) -> bool {
    s.draft_key().is_some_and(|thread| s.composer.outgoing.iter().any(|item| &item.thread == thread && item.state == "transcribing"))
}
fn sprite(art: &Option<Sprite>, animate: bool) -> El {
    let mut out = el().size(48.0, 26.0).a11y_hidden();
    if let Some(art) = art {
        let image = if animate { &art.animated } else { &art.still };
        out = out.pixels(image.pixels()).image_filter(ImageFilter::Nearest);
    }
    out
}
pub fn working_hush(s: &State, animate: bool) -> El {
    sprite(&s.voice_ui.working, animate && !s.transcript_reduced_motion.get())
}
pub fn badge(s: &State, working: bool) -> Option<El> {
    let t = s.preferences.theme();
    let small = crate::responsive::small(s);
    let draft = s.draft_key();
    let failed = draft.is_some() && s.composer.screen.failed_draft.as_ref() == draft;
    let alert = if failed || s.composer.error.is_some() || s.downloads.error.is_some() {
        Some("Something went wrong.")
    } else if s.composer_stale() {
        Some("Connection lost.")
    } else if draft.is_some_and(|key| s.draft_store.problem(key).is_some()) {
        Some("Draft not saved.")
    } else { None };
    // An audio receipt can overlap a running agent while a prompt is queued.
    let (art, key, label, name, action) = if let Some(message) = alert {
        (&s.voice_ui.error, "hush-error", message, "", message)
    } else if transcribing(s) {
        (&s.voice_ui.transcribing, "hush-transcription", "Kimaki is transcribing your audio", "Kimaki", "transcribing…")
    } else if working {
        (&s.voice_ui.working, "composer-activity", "Agent is working", "Agent", if small { "working…" } else { "is working…" })
    } else { return None; };
    let sprite = sprite(art, !s.transcript_reduced_motion.get());
    let accent = if alert.is_some() { t.danger } else { t.accent };
    let mut status=row().key(key).role(if alert.is_some() { "alert" } else { "status" }).label(label)
        .pin(None,Some(-16.0),Some(17.0),None).h(30.0).px(10.0).gap(if small{5.0}else{9.0}).center_y().radius(9.0)
        .fill(crate::appearance::mix(accent,t.surface,0.10)).border(1.0,crate::appearance::mix(accent,t.rule,0.35))
        .child(sprite);
    let font=TextStyle::new(if small{10.0}else{11.0},400.0).lh(17.05);
    if !small && !name.is_empty() {status=status.child(text(name).font(font).color(t.ink));}
    status = status.child(text(action).font(font).color(t.text));
    if failed {
        status = status.child(el().key("dismiss-screen-error").role("button").label("Dismiss error")
            .focusable(true).focus_ring(2.0, 2.0, t.ink).size(24.0,24.0).center()
            .child(text("×").color(t.text))
            .on_press(|s: &mut State| s.composer.screen.failed_draft = None));
    }
    Some(status)
}
fn amplitude(peaks:&[f32])->f32 {
    let recent=&peaks[peaks.len().saturating_sub(3)..];
    (3.0*recent.iter().sum::<f32>()/recent.len().max(1) as f32).clamp(0.0,1.0).sqrt()
}
pub fn ribbon(s: &State) -> El {
    let live = &s.composer.recording.live;
    let reduced=s.transcript_reduced_motion.get();
    let animate=!reduced && s.window_visible && live.state=="recording";
    let time=if reduced {0.0} else {s.voice_ui.phase_time as f32};
    el().key("recording-aurora").h(44.0).w_full().a11y_hidden().shader(ElementShader::new(include_str!("voice_aurora.wgsl"))
        .clock(animate).uniform_f32(amplitude(&live.peaks)).uniform_f32(time)
        .uniform_f32(if s.preferences.mode == crate::appearance::Mode::Light { 0.62 } else { 1.0 })
        .uniform_f32(s.voice_ui.level).uniform_f32(s.voice_ui.at as f32).uniform_f32(if animate{1.0}else{0.0}))
}

#[cfg(test)]
mod tests {
    #[test] fn aurora_clock_ignores_irregular_telemetry_and_freezes_through_pause() {
        let mut v=super::Visuals::default();
        v.sample(10.0,"recording",&[0.2]);
        v.sample(10.31,"recording",&[0.5]);
        v.sample(10.82,"paused",&[0.5]);
        v.sample(34.0,"recording",&[0.1]);
        assert!((v.phase_time-0.82).abs()<0.0001);
        v.sample(34.18,"recording",&[0.3]);
        assert!((v.phase_time-1.0).abs()<0.0001);
        v.sample(34.3,"finalizing",&[]);
        assert_eq!(v.phase_time,0.0);
    }
    use super::*;
    fn working_session(s: &mut State) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        s.projects = vec![crate::client::Project {
            id: "100000000000000100".into(), name: "Fixture".into(),
            sessions: vec![crate::client::Session {
                id: "ses_fixture".into(), thread_id: s.thread.clone(), title: "Fixture".into(), guild_id: None,
                status: "working".into(), updated_at: now, response_at: None, agent_count: 1,
            }],
        }];
        s.transcript_stale = false;
        s.chat_header.accept_snapshot(&crate::client::Snapshot {
            checked_at: None, attention_available: true, projects: vec![], health: Some("connected".into()), last_success_at: Some(now),
        }, 0.0);
    }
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
            if std::env::var_os("THREADDECK_WORKING_PREVIEW").is_some() {
                s.composer.outgoing.clear();
                working_session(&mut s);
            }
            s
        },|s:&State,_|rune::col().w_full().h_full().padding(24.0).gap(30.0).fill(s.preferences.theme().ground)
            .child(ribbon(s)).child(crate::compose_ui::view(s)));
        spec.fonts = crate::typography::FONTS;
        spec.families = crate::typography::FAMILIES;
        spec.setup = Some(|s,waker|s.voice_ui.load(&ImageCache::new(waker)));
        rune::App::new(spec).srgb_blend(true).args(vec!["--snap".into(),output,"--at".into(),"0.4".into(),"--fps".into(),"10".into()]).run();
    }
    #[test]
    fn current_draft_transcription_takes_the_working_slot_without_moving_the_editor() {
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
                rt.update(|s,_|working_session(s)); rt.frame(0.0);
                assert!(rt.find("composer-activity").is_some());
                assert_eq!(before[..2], [rt.find("composer-box"),rt.find("composer-tools")]);
                rt.update(|s,_|s.composer.screen.failed_draft=Some(thread.clone())); rt.frame(0.0);
                assert!(rt.find("hush-error").is_some());
                assert!(rt.find("dismiss-screen-error").is_some());
                assert!(rt.find("composer-activity").is_none());
                assert!(!rt.state.composer.screen.blocks(&thread));
                assert_eq!(before[..2], [rt.find("composer-box"),rt.find("composer-tools")]);
                rt.update(|s,_|s.composer.screen.failed_draft=Some("other".into())); rt.frame(0.0);
                assert!(rt.find("hush-error").is_none());
                assert!(rt.find("composer-activity").is_some());
                rt.update(|s,_|s.composer.outgoing[0].state="transcribing".into()); rt.frame(0.0);
                assert!(rt.find("composer-activity").is_none());
                assert!(transcribing(&rt.state)); assert!(rt.find("hush-transcription").is_some());
                assert_eq!(before,[rt.find("composer-box"),rt.find("composer-tools"),rt.find("send-message")]);
                assert_eq!(rt.state.composer.drafts[&thread].text.text,"Keep this draft");
                rt.update(|s,_|s.composer.outgoing[0].thread="other".into()); rt.frame(0.0);
                assert!(!transcribing(&rt.state)); assert!(rt.find("hush-transcription").is_none());
                assert!(rt.find("composer-activity").is_some());
                rt.update(|s,_|s.chat_header.invalidate()); rt.frame(0.0);
                assert!(rt.find("composer-activity").is_none());
                rt.update(|s,_|{s.composer.outgoing[0].thread=thread.clone();s.composer.outgoing[0].state="failed".into();}); rt.frame(0.0);
                assert!(rt.find("hush-transcription").is_none());
            }
        }
    }
}
