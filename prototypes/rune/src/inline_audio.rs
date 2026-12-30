//! Native inline controls over an isolated, byte-only Windows media engine.
use crate::{State, audio_bridge::{Command, Snapshot}, audio_playback::{Player, Event}, client::Attachment};
use rune::{Anim, Drag, El, Latest, Orientation, Side, TextStyle, Tx, col, el, row, text};
use std::{collections::VecDeque,time::{Duration, Instant}};

#[derive(Clone,Copy)]
struct Settings { volume:f64, last_volume:f64, speed:f64 }
impl Default for Settings {
    fn default()->Self{Self{volume:1.0,last_volume:1.0,speed:1.0}}
}

pub struct Audio {
    pub key: String, owner: Option<String>, player: Option<Player>,
    worker: Latest<(u64, Result<Vec<u8>, String>)>, revision: u64, mime: Option<&'static str>,
    pub live: Snapshot, settings:VecDeque<(String,Settings)>, pub volume_open: bool, volume_key:String,
    waiting: bool, started: Option<Instant>, sample_time: f32, waveform: Option<String>,
}
impl Default for Audio {
    fn default()->Self{Self{key:String::new(),owner:None,player:None,worker:Default::default(),revision:0,mime:None,live:Default::default(),settings:Default::default(),volume_open:false,volume_key:String::new(),waiting:false,started:None,sample_time:0.0,waveform:None}}
}
impl Audio {
    fn settings(&self,key:&str)->Settings {
        self.settings.iter().find(|(id,_)|id==key).map(|(_,values)|*values).unwrap_or_default()
    }
    // A user can adjust an idle card without changing the currently playing one.
    // Only keep settings for recently adjusted controls, never transcript data.
    fn adjust(&mut self,key:&str,update:impl FnOnce(&mut Settings)->Command){
        let mut values=self.settings(key);
        let command=update(&mut values);
        self.settings.retain(|(id,_)|id!=key);
        self.settings.push_front((key.to_owned(),values));
        self.settings.truncate(64);
        if self.key==key {self.send(command);}
    }
    pub fn stop(&mut self){self.revision+=1;self.player=None;self.key.clear();self.owner=None;self.live=Default::default();self.waiting=false;self.volume_open=false;self.started=None;self.waveform=None;}
    fn begin(&mut self,key:String,owner:Option<String>,mime:&'static str){self.stop();self.key=key;self.owner=owner;self.mime=Some(mime);self.live.state="loading".into();self.waiting=true;self.started=Some(Instant::now());}
    fn fail(&mut self,error:String){self.player=None;self.waiting=false;self.live.state="failed".into();self.live.error=Some(error);}
    fn send(&self,command:Command){if let Some(player)=&self.player{player.command(command);}}
}
pub fn published_key(message:&str,file:&Attachment)->String{format!("audio-{message}-{}",file.id)}
pub const RECORDING: &str="local-recording-preview";
pub fn play_published(s:&mut State,message:&str,file:&Attachment){
    let key=published_key(message,file);
    if toggle(s,&key){return;}
    let Some(thread)=s.thread.clone()else{return;};
    let Some(mime)=crate::audio_playback::mime(&file.filename,file.content_type.as_deref())else{return;};
    if s.demo||s.replay_mode||crate::audio_recording::capturing(s)||file.size>crate::audio_playback::LIMIT as u64
        ||![thread.as_str(),message,file.id.as_str()].iter().all(|id|crate::identity::valid_id(id)){return;}
    s.preview.player=None;s.composer.recording.player=None;
    s.inline_audio.begin(key,Some(thread.clone()),mime);
    s.inline_audio.waveform=file.waveform.clone();
    let path=format!("/api/chat/threads/{thread}/messages/{message}/attachments/{}",file.id);
    let revision=s.inline_audio.revision;
    s.inline_audio.worker.request((s.port,path,revision),|(port,path,revision)|{
        (revision,crate::attachments::download(port,&path,crate::audio_playback::LIMIT as u64))
    });
}
fn toggle(s:&mut State,key:&str)->bool{
    if s.inline_audio.key!=key||s.inline_audio.player.is_none(){return false;}
    let command=if s.inline_audio.live.state=="playing"{Command::Pause}else{Command::Play};
    s.inline_audio.send(command);true
}
pub fn play_recording(s:&mut State,recording:crate::audio_recording::Recording){
    if toggle(s,RECORDING){return;}
    let Some(mime)=crate::audio_playback::mime(&recording.name,Some(&recording.mime))else{return;};
    s.inline_audio.begin(RECORDING.into(),s.draft_key().cloned(),mime);
    match crate::audio_playback::launch_inline(recording.bytes.as_ref().clone(),mime,&s.preferences,None){
        Ok(player)=>s.inline_audio.player=Some(player),Err(error)=>s.inline_audio.fail(error),
    }
}
pub fn poll(s:&mut State,now:f64,tx:&mut Tx)->bool{
    let mut changed=false;
    if !s.inline_audio.key.is_empty()&&(s.draft_key()!=s.inline_audio.owner.as_ref()||!s.conversation_visible()){s.inline_audio.stop();return true;}
    if let Some((revision,result))=s.inline_audio.worker.take(){
        if revision==s.inline_audio.revision&&!s.inline_audio.key.is_empty(){
            changed=true;
            match result.and_then(|bytes|crate::audio_playback::launch_inline(bytes,s.inline_audio.mime.unwrap_or(""),&s.preferences,s.inline_audio.waveform.take())){
                Ok(player)=>s.inline_audio.player=Some(player),Err(error)=>s.inline_audio.fail(error),
            }
        }
    }
    for _ in 0..8{
        let Some(event)=s.inline_audio.player.as_mut().and_then(Player::poll)else{break;};changed=true;
        match event{
            Event::Update(snapshot)=>{
                if s.inline_audio.waiting&&snapshot.state=="ready"{
                    s.inline_audio.waiting=false;
                    let settings=s.inline_audio.settings(&s.inline_audio.key);
                    s.inline_audio.send(Command::Volume{value:settings.volume});
                    s.inline_audio.send(Command::Speed{value:settings.speed});
                    s.inline_audio.send(Command::Play);
                }
                let failed=snapshot.state=="failed";
                s.inline_audio.live=snapshot;
                s.inline_audio.sample_time=now as f32;
                if failed{s.inline_audio.player=None;s.inline_audio.waiting=false;}
            }
            Event::Closed=>{s.inline_audio.player=None;s.inline_audio.live.state="paused".into();s.inline_audio.waiting=false;},
            Event::Failed(error)=>s.inline_audio.fail(error),Event::Ready=>{},
        }
    }
    if s.inline_audio.waiting&&s.inline_audio.started.is_some_and(|t|t.elapsed()>Duration::from_secs(45)){
        s.inline_audio.fail("Audio engine did not become ready. Retry playback or download the attachment.".into());changed=true;
    }
    if s.inline_audio.player.is_some()||s.inline_audio.waiting{tx.wake_after(Duration::from_millis(80));}
    changed
}
pub fn icon(name:&str,size:f32,color:rune::Color)->El{
    macro_rules! glyph{($name:literal)=>{&rune::Icon{name:concat!("audio-",$name),view:24.0,body:include_str!(concat!("../assets/attachments/",$name,".svg"))}};}
    let glyph=match name{"Pause"=>glyph!("Pause"),"Mic"=>glyph!("Mic"),"Trash2"=>glyph!("Trash2"),"ArrowUp"=>glyph!("ArrowUp"),"Volume2"=>glyph!("Volume2"),"VolumeX"=>glyph!("VolumeX"),_=>glyph!("Play")};
    rune::icon(glyph,size).color(color).a11y_hidden()
}
fn font(size:f32)->TextStyle{TextStyle::new(size,400.0).lh(size*1.55)}
pub fn button(s:&State,key:String,label:&str,glyph:&str,accent:bool,disabled:bool,callback:impl Fn(&mut State,&mut Tx)+'static)->El{
    let t=s.preferences.theme();
    el().key(key).role("button").label(label).help(label).help_side(Side::Top).help_delay(0.35).focusable(true).disabled(disabled)
        .size(30.0,30.0).min_w(30.0).center().radius(if accent{15.0}else{4.0}).fill(if accent{t.accent}else{rune::Color::TRANSPARENT})
        .hover_fill(if accent{t.accent}else{t.hover}).hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,3.0,t.ink)
        .child(icon(glyph,if accent{15.0}else{17.0},if accent{t.ground}else{t.muted})).on_press(callback)
}
// Display-only fallback. Never put placeholder data in media telemetry.
const SKELETON: [u8; 44] = [2,4,7,5,3,6,9,5,7,3,2,4,3,5,8,6,4,7,5,2,3,2,5,7,4,6,8,5,3,4,2,3,6,5,8,6,4,5,3,2,4,6,4,2];

// Eight timing/theme uniforms leave 56 bins for the whole clip. Preserve
// short transients when reducing Discord's variable-length peak array.
fn wave(s:&State, peaks:&[f32], elapsed:f64, duration:f64, playing:bool, speed:f64)->El {
    let animate=playing && s.window_visible && !s.transcript_reduced_motion.get() && duration>0.0;
    let mut shader=rune::ElementShader::new(include_str!("prism.wgsl")).clock(animate)
        .uniform_f32(elapsed as f32).uniform_f32(duration as f32)
        .uniform_f32(s.inline_audio.sample_time).uniform_f32(if animate {speed as f32} else {0.0})
        .uniform_f32(if s.preferences.mode==crate::appearance::Mode::Light {0.62} else {1.0})
        .uniform_f32(if playing {1.0} else {0.0}).uniform_vec2([if peaks.is_empty() {1.0} else {0.0},0.0]);
    for i in 0..56 {
        if peaks.is_empty() {
            shader=shader.uniform_f32(SKELETON[i % SKELETON.len()] as f32 / 10.0);
            continue;
        }
        let start=i*peaks.len()/56;
        let end=((i+1)*peaks.len()/56).max(start+1).min(peaks.len());
        shader=shader.uniform_f32(peaks[start..end].iter().copied().fold(0.0,f32::max));
    }
    el().w_full().h(32.0).a11y_hidden().shader(shader)
}
pub fn sending_wave(s: &State, peaks: &[f32], duration: f64) -> El {
    wave(s, peaks, 0.0, duration, false, 1.0)
}
pub fn clock(seconds:f64)->String{let n=if seconds.is_finite(){seconds.max(0.0).floor()as u64}else{0};format!("{}:{:02}",n/60,n%60)}
fn seek(s:&mut State,key:&str,value:f64){if s.inline_audio.key==key&&s.inline_audio.live.duration>0.0{let seconds=value.clamp(0.0,s.inline_audio.live.duration);s.inline_audio.send(Command::Seek{seconds});s.inline_audio.live.time=seconds;}}
fn volume(s:&mut State,value:f64){
    if !s.inline_audio.volume_open || !value.is_finite(){return;}
    let key=s.inline_audio.volume_key.clone();
    s.inline_audio.adjust(&key,|settings|{
        settings.volume=value.clamp(0.0,1.0);
        if settings.volume>0.0{settings.last_volume=settings.volume;}
        Command::Volume{value:settings.volume}
    });
}
pub fn player(s:&State,key:&str,name:&str,initial_duration:f64,peaks:&[f32],forward:El,play:impl Fn(&mut State,&mut Tx)+'static)->El{
    let t=s.preferences.theme();let active=s.inline_audio.key==key;
    let settings=s.inline_audio.settings(key);
    let live=active.then_some(&s.inline_audio.live);let duration=live.filter(|v|v.duration>0.0).map_or(initial_duration,|v|v.duration);
    let elapsed=live.map_or(0.0,|v|v.time);let busy=live.is_some_and(|v|v.state=="loading");let playing=live.is_some_and(|v|v.state=="playing");
    let label=if busy{"Loading audio…".to_owned()}else if playing{format!("Pause {name}")}else if live.is_some_and(|v|v.state=="failed"){format!("Retry {name}")}else{format!("Play {name}")};
    let mut controls=row().key(format!("{key}-controls")).w_full().min_h(44.0).pl(6.0).pr(10.0).py(6.0).gap(10.0).center_y().radius(24.0).fill(t.row)
        .child(button(s,format!("{key}-play"),&label,if playing{"Pause"}else{"Play"},true,busy||crate::audio_recording::capturing(s),play));
    let id=key.to_owned();let id2=id.clone();let id3=id.clone();let id4=id.clone();
    let track=el().key(format!("{key}-seek")).role("slider").label(format!("Seek {name}")).orientation(Orientation::Horizontal).focusable(true).disabled(!active||s.inline_audio.player.is_none()||s.inline_audio.live.duration<=0.0)
        .range_value(elapsed,0.0,duration.max(1.0)).a11y_value(format!("{} of {}",clock(elapsed),clock(duration))).grow(1.0).min_w(40.0).h(32.0).focus_ring(2.0,4.0,t.ink)
        .child(wave(s,live.filter(|v|!v.peaks.is_empty()).map_or(peaks,|v|v.peaks.as_slice()),elapsed,duration,playing,settings.speed))
        .on_drag(move|s:&mut State,drag:&mut Drag,_:&mut Tx|{if drag.w>0.0{seek(s,&id,(drag.x/drag.w).clamp(0.0,1.0)as f64*duration);}})
        .on_step(move|s:&mut State,step,_|seek(s,&id2,s.inline_audio.live.time+step as f64*0.1))
        .on_step_limit(move|s:&mut State,end,_|seek(s,&id3,if end{duration}else{0.0}))
        .on_set_value(move|s:&mut State,value,_|seek(s,&id4,value));
    controls=controls.child(track).child(text(if busy{"…".into()}else{clock((duration-elapsed).max(0.0))}).label(format!("Remaining time for {name}")).font(font(11.0)).color(t.muted).min_w(30.0));
    let speed_key=key.to_owned();
    controls=controls.child(el().key(format!("{key}-speed")).role("button").label(format!("Playback speed for {name}: {}×",settings.speed)).help("Playback speed · click to cycle").help_side(Side::Top).help_delay(0.35).focusable(true).min_w(34.0).px(4.0).py(2.0).radius(4.0)
        .fill(crate::appearance::mix(t.muted,t.row,0.1)).hover_fill(t.hover).hover_group().focus_ring(2.0,3.0,t.ink).child(text(format!("{}×",settings.speed)).font(TextStyle::new(10.0,400.0).lh(13.0)).color(t.muted).group_color(t.text))
        .on_press(move|s:&mut State|s.inline_audio.adjust(&speed_key,|prefs|{
            let speeds=[1.0,1.5,1.75,2.0];let index=speeds.iter().position(|n|*n==prefs.speed).unwrap_or(0);
            prefs.speed=speeds[(index+1)%speeds.len()];Command::Speed{value:prefs.speed}
        })));
    let volume_key=key.to_owned();let group_key=key.to_owned();let open=s.inline_audio.volume_open&&s.inline_audio.volume_key==key;
    let mut volume_group=el().key(format!("{key}-volume-group")).on_focus_within_change(move|s:&mut State,inside,_|{if !inside&&s.inline_audio.volume_key==group_key{s.inline_audio.volume_open=false;}})
        .on_key(|s:&mut State,event,tx|{if event.key==rune::Key::Escape&&s.inline_audio.volume_open{s.inline_audio.volume_open=false;tx.focus(format!("{}-volume",s.inline_audio.volume_key),true);true}else{false}})
        .child(button(s,format!("{key}-volume"),&format!("Adjust volume for {name}"),if settings.volume==0.0{"VolumeX"}else{"Volume2"},false,false,move|s,tx|{s.inline_audio.volume_open=!(s.inline_audio.volume_open&&s.inline_audio.volume_key==volume_key);s.inline_audio.volume_key=volume_key.clone();if s.inline_audio.volume_open{tx.focus("inline-volume-slider",true);}}).help("Volume").expanded(open).controls("inline-volume-popover").size(24.0,28.0).min_w(24.0));
    if open{
        volume_group=volume_group.child(col().key("inline-volume-popover").role("group").label("Volume controls").pin(Some(-7.0),None,None,Some(38.0)).w(38.0).padding(8.0).gap(6.0).items_center().radius(10.0).fill(t.surface)
            .child(el().key("inline-volume-slider").role("slider").label(format!("Volume for {name}")).orientation(Orientation::Vertical).focusable(true).range_value(settings.volume,0.0,1.0).a11y_value(format!("{}%",(settings.volume*100.0).round())).size(16.0,72.0).radius(8.0).fill(t.rule).focus_ring(2.0,3.0,t.ink)
                .child(el().pin(Some(0.0),None,Some(0.0),Some(0.0)).h(72.0*settings.volume as f32).radius(8.0).fill(t.accent))
                .on_drag(|s:&mut State,drag:&mut Drag,_:&mut Tx|{if drag.h>0.0{volume(s,1.0-(drag.y/drag.h)as f64);}})
                .on_step(|s:&mut State,step,_|volume(s,s.inline_audio.settings(&s.inline_audio.volume_key).volume+step as f64*0.05))
                .on_step_limit(|s:&mut State,end,_|volume(s,if end{1.0}else{0.0})).on_set_value(|s:&mut State,value,_|volume(s,value))
                .on_key(|s:&mut State,event,tx|{if event.key==rune::Key::Escape{s.inline_audio.volume_open=false;tx.focus(format!("{}-volume",s.inline_audio.volume_key),true);true}else{false}}))
            .child(button(s,"inline-mute".into(),&format!("{} {name}",if settings.volume==0.0{"Unmute"}else{"Mute"}),if settings.volume==0.0{"VolumeX"}else{"Volume2"},false,false,move|s,_|volume(s,if settings.volume==0.0{settings.last_volume}else{0.0})).size(22.0,22.0).min_w(22.0)));
    }
    controls=controls.child(volume_group).child(forward);
    let mut out=col().key(key.to_owned()).role("group").label("Audio playback").w_full().gap(4.0).child(controls);
    if let Some(error)=live.and_then(|v|v.error.as_ref()){out=out.child(text(error).role("alert").font(font(11.0)).color(t.danger).w_full().wrap());}
    out
}

#[cfg(test)]mod tests{
    use super::*;
    #[test] #[ignore]
    fn prism_gpu_preview() {
        let output=std::env::var("THREADDECK_PRISM_SNAPSHOT").unwrap();
        let mut spec=rune::AppSpec::new("Prism playback",(470.0,150.0),||{
            let mut s=crate::initial();
            s.inline_audio.key="fixture".into();
            s.inline_audio.live=Snapshot{state:"playing".into(),duration:24.0,time:14.0,
                peaks:(0..64).map(|i|((i as f32*0.34).sin()*(i as f32*2.55).cos()).abs()).collect(),..Default::default()};
            s
        },|s:&State,_|col().w_full().h_full().padding(20.0).gap(16.0).fill(s.preferences.theme().surface)
            .child(player(s,"idle","idle.wav",34.0,&[],el(),|_,_|{}))
            .child(player(s,"fixture","sample.wav",0.0,&[],el(),|_,_|{})));
        spec.fonts=&[include_bytes!("../../../public/fonts/JetBrainsMono-Regular.woff2")];
        spec.families=("JetBrains Mono","JetBrains Mono");
        rune::App::new(spec).srgb_blend(true).args(vec!["--snap".into(),output,"--at".into(),"0.2".into(),"--fps".into(),"10".into()]).run();
    }
    #[test]fn mounted_players_do_not_fetch_or_start_audio(){
        let mut s=crate::initial();s.demo=true;
        let mut rt=rune::Runtime::new(s,|s:&State,_|player(s,"fixture","sample.wav",12.0,&[],el(),|_,_|{}),(500.0,240.0),rune::Env::new(true,1.0));rt.frame(0.0);
        assert!(rt.state.inline_audio.key.is_empty());assert!(rt.state.inline_audio.player.is_none());
        assert!(rt.find("fixture-play").is_some());assert!(rt.find("fixture-seek").is_some());
        let(x,y)=rt.find("fixture-speed").unwrap();rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        assert_eq!(rt.state.inline_audio.settings("fixture").speed,1.5);assert!(rt.state.inline_audio.key.is_empty());
        assert_eq!(rt.state.inline_audio.settings("other").speed,1.0);
        let(x,y)=rt.find("fixture-volume").unwrap();rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        assert!(rt.find("inline-volume-slider").is_some());
        rt.key(rune::Key::Down.into());rt.frame(0.0);
        assert_eq!(rt.state.inline_audio.settings("fixture").volume,0.95);
        assert_eq!(rt.state.inline_audio.settings("other").volume,1.0);
        rt.key(rune::KeyEvent{key:rune::Key::Escape,mods:Default::default()});rt.frame(0.0);
        assert!(!rt.state.inline_audio.volume_open);
    }
    #[test]fn audio_survives_an_inactive_review_tab_but_stops_on_navigation(){
        let mut s=crate::initial();s.catch_up.tab_open=true;s.catch_up.visible=false;
        s.inline_audio.begin("fixture".into(),s.draft_key().cloned(),"audio/wav");
        let mut rt=rune::Runtime::new(s,|_:&State,_|el(),(500.0,240.0),rune::Env::default());
        rt.update(|s,tx|{poll(s,0.0,tx);});assert!(rt.state.inline_audio.waiting);
        rt.update(|s,tx|{s.catch_up.visible=true;poll(s,0.1,tx);});assert!(!rt.state.inline_audio.waiting);
    }
    #[test]fn stopping_invalidates_late_downloads_and_never_submits(){
        let mut audio=Audio::default();audio.begin("fixture".into(),Some("draft".into()),"audio/wav");let revision=audio.revision;
        audio.stop();assert_ne!(revision,audio.revision);assert!(audio.key.is_empty());assert!(!audio.waiting);
    }
}
