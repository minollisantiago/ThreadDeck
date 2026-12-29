//! The workspace owns the helper. Dropping a pending ticket drops its receiver,
//! so a late HTTP reply cannot launch a microphone after cancellation.
use crate::{State, ui::button};
use rune::{El, ElementShader, PhysicalInput, PhysicalKeyCode, Tx, col, el, row, text};
use serde_json::{Value, json};
use std::{io::{BufRead, BufReader, Write},process::{Child,Command,Stdio},sync::mpsc,time::{Duration,Instant}};

struct Media { child:Child, events:mpsc::Receiver<Value> }
impl Drop for Media {
    fn drop(&mut self) { let _=self.child.kill(); let _=self.child.wait(); }
}
impl Media {
    fn launch(ticket:Value)->Result<Self,String> {
        if ticket["token"].as_str().is_none(){return Err(ticket["error"].as_str().unwrap_or("Voice unavailable").into());}
        let exe=std::env::current_exe().map_err(|e|e.to_string())?.with_file_name("threaddeck-voice.exe");
        let child=Command::new(exe).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_|"Install the Voice media helper.")?;
        let (tx,events)=mpsc::sync_channel(32);
        let mut media=Self{child,events};
        let out=media.child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Ok(value)=serde_json::from_str(&line) {if tx.send(value).is_err(){break;}}
            }
        });
        writeln!(media.child.stdin.as_mut().unwrap(),"{ticket}").map_err(|_|"Voice helper unavailable")?;
        Ok(media)
    }
}
#[derive(Default)]
pub struct Call {
    ticket:Option<mpsc::Receiver<Result<Value,String>>>, media:Option<Media>,
    starting:Option<Instant>, since:Option<Instant>, seconds:u64, muted:bool,
    level:f32, output:f32, mic_time:f32, agent_time:f32, at:f32, error:Option<String>,
    selected:Option<String>, target:Option<String>, action:Option<String>,
}
impl Call {
    pub fn active(&self)->bool { self.starting.is_some() || self.since.is_some() }
    fn fail(&mut self,error:String)->bool { *self=Self{error:Some(error),..Default::default()};true }
}
pub fn enabled(s:&State)->bool { !s.demo && !s.detached && s.plugins.voice().is_some_and(|p|p.enabled) }
pub fn toggle(s:&mut State,tx:&mut Tx){
    if s.voice_call.active() {s.voice_call=Call::default();return;}
    if !enabled(s){return;}
    if crate::responsive::narrow(s){crate::responsive::reveal(s,tx);} else {s.preferences.sidebar_hidden=false;}
    if s.composer.recording.target.is_some(){s.voice_call.fail("Finish the audio note first.".into());return;}
    if s.composer.screen.active(){s.voice_call.fail("Finish recording your screen first.".into());return;}
    if let Some(p)=s.plugins.voice().filter(|p|!p.available){s.voice_call.fail(p.reason.clone().unwrap_or_default());return;}
    let (send,rx)=mpsc::channel();let port=s.port;
    s.voice_call=Call{starting:Some(Instant::now()),ticket:Some(rx),..Default::default()};
    std::thread::spawn(move || {let _=send.send(crate::client::post_timeout(port,"/api/plugins/voice/connect",&json!({}),Duration::from_secs(10)));});
}
pub fn shortcut(s:&mut State,input:&PhysicalInput,tx:&mut Tx)->bool {
    if let PhysicalInput::Key{key:PhysicalKeyCode::Space,mods,pressed,repeat,..}=input {
        if enabled(s) && mods.ctrl && mods.shift && !mods.alt && !mods.logo {
            if *pressed && !*repeat {toggle(s,tx);}
            return true;
        }
    }
    false
}
pub fn poll(s:&mut State,now:f64)->bool {
    if !s.voice_call.active(){return false;}
    if !enabled(s){s.voice_call=Default::default();return true;}
    let c=&mut s.voice_call;
    if c.starting.is_some_and(|t|t.elapsed().as_secs()>60){return c.fail("Voice connection timed out.".into());}
    if let Some(Ok(ticket))=c.ticket.as_ref().map(|r|r.try_recv()){
        c.ticket=None;
        match ticket.and_then(Media::launch){Ok(m)=>c.media=Some(m),Err(e)=>return c.fail(e)}
    }
    let Some(media)=&mut c.media else{return false};
    let mut changed=false;
    for _ in 0..32 {
        let event=match media.events.try_recv(){Ok(v)=>v,Err(mpsc::TryRecvError::Empty)=>break,Err(_)=>return c.fail("Voice helper disconnected.".into())};
        changed=true;
        if let Some(action)=event["action"].as_str(){c.action=Some(action.chars().take(19).collect());c.target=event["thread"].as_str().map(String::from);}
        if event["ended"]==true{return c.fail(event["error"].as_str().unwrap_or("Call ended").into());}
        if event["ready"]==true{c.since=Some(Instant::now());c.starting=None;}
        if let Some(level)=event["level"].as_f64(){
            c.level=level as f32; c.at=now as f32;
            c.mic_time=event["micTime"].as_f64().unwrap_or_default() as f32;
            if let Some(output)=event["output"].as_f64(){
                c.output=output as f32;
                c.agent_time=event["agentTime"].as_f64().unwrap_or_default() as f32;
            }
        }
        if let Some(muted)=event["muted"].as_bool(){c.muted=muted;}
    }
    let selected=if s.plugins.visible || s.schedules.visible || s.proposals.visible {None}else{s.thread.clone()};
    if c.since.is_some() && c.selected!=selected {
        c.selected=selected;
        if writeln!(media.child.stdin.as_mut().unwrap(),"select:{}",c.selected.as_deref().unwrap_or("")).is_err(){return c.fail("Lost voice controls.".into());}
    }
    let seconds=c.since.map_or(0,|t|t.elapsed().as_secs());
    changed|=seconds!=c.seconds;c.seconds=seconds;changed
}
pub fn sidebar(s:&State,content:El)->El {
    if !enabled(s) || (!s.voice_call.active() && s.voice_call.error.is_none()){return content;}
    let c=&s.voice_call;let t=s.preferences.theme();
    let mut hub=col().key("voice-hub").w_full().padding(10.0).gap(6.0).fill(t.surface).radius(12.0).border(1.0,t.rule);
    if !c.active(){
        if let Some(error)=&c.error{hub=hub.child(crate::proposals::copy(s,error));}
        hub=hub.child(button(t,"voice-dismiss","Dismiss",false,|s,_|s.voice_call.error=None).w_full());
    }else{
        let status=if c.starting.is_some(){"Connecting…"}else if c.output>0.04 && c.output>=c.level{"Agent"}else if c.muted{"Muted"}else if c.level>0.04{"You"}else{"Listening"};
        let animate=c.since.is_some()&&!s.transcript_reduced_motion.get()&&s.window_visible;
        let controls=row().w_full().gap(5.0).center_y()
            .child(if let Some(action)=&c.action {button(t,"voice-target",action,false,|s,tx|{
                if let Some(session)=s.projects.iter().flat_map(|p|&p.sessions).find(|item|item.thread_id.is_some() && item.thread_id==s.voice_call.target).cloned(){crate::open_thread(s,session,tx);}
            }).grow(1.0).min_w(0.0).clip_x()}else{text("Voice Hub").color(t.ink).min_w(0.0).clip_x()})
            .child(text(status).color(t.ink).grow(1.0))
            .child(text(format!("{:02}:{:02}",c.seconds/60,c.seconds%60)).color(t.muted))
            .child(button(t,"voice-mute",if c.muted{"Unmute"}else{"Mute"},c.muted,|s,_|{
                let c=&mut s.voice_call;
                if let Some(stdin)=c.media.as_mut().and_then(|m|m.child.stdin.as_mut()) {
                    if writeln!(stdin,"{}",if c.muted{"resume"}else{"mute"}).is_err(){c.fail("Lost voice controls.".into());}
                }
            }).disabled(c.since.is_none()))
            .child(button(t,"voice-end","End call",true,toggle));
        let wave=ElementShader::new(include_str!("voice_relay.wgsl")).clock(animate && c.level+c.output>0.0)
            .uniform_f32(c.level).uniform_f32(c.output)
            .uniform_f32(if s.preferences.mode==crate::appearance::Mode::Light{0.62}else{1.0})
            .uniform_f32(if animate{c.mic_time}else{0.0}).uniform_f32(if animate{c.agent_time}else{0.0})
            .uniform_f32(c.at).uniform_f32(if animate{1.0}else{0.0});
        hub=hub.child(controls).child(el().key("voice-call-wave").w_full().h(64.0).a11y_hidden().shader(wave));
    }
    col().key("voice-sidebar").h_full().w_full().gap(30.0).child(el().grow(1.0).min_h(0.0).w_full().clip_y().child(content)).child(hub)
}
