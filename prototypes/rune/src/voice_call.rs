//! The workspace owns the helper. Dropping a pending ticket drops its receiver,
//! so a late HTTP reply cannot launch a microphone after cancellation.
use crate::{State, appearance::hex, shell, ui::button};
use rune::{Cursor, El, ElementShader, Icon, PhysicalInput, PhysicalKeyCode, TextStyle, Tx, col, el, row, text};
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
const MIC: Icon = Icon { name: "voice-mic", view: 24.0, body: include_str!("../assets/composer/Mic.svg") };
const MUTED: Icon = Icon { name: "voice-muted", view: 24.0, body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" d="M2 2l20 20M9 9v3a3 3 0 0 0 5 2M10 3a3 3 0 0 1 5 2v4M5 10v2a7 7 0 0 0 12 5M19 10v2M12 19v3"/>"# };
const HANG_UP: Icon = Icon { name: "voice-end", view: 24.0, body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="M2 14v-2C2 5 22 5 22 12v2q0 2-2 2l-3-1q-1 0-1-2v-1q-4-1.5-8 0v1q0 2-1 2l-3 1q-2 0-2-2Z"/>"# };

fn control(key: &str, label: &str, icon: &'static Icon, press: fn(&mut State, &mut Tx)) -> El {
    let (ink, fill, line, hover) = if key == "voice-end" {
        ("#ff8c99", "#452735", "#713a4a", "#60303e")
    } else {
        ("#ededf3", "#31313e", "#454553", "#454656")
    };
    el().key(key).role("button").label(label).help(label).cursor(Cursor::Pointer).focusable(true)
        .size(36.0,36.0).min_w(36.0).radius(18.0).center().fill(hex(fill)).border(1.0,hex(line))
        .hover_fill(hex(hover)).focus_ring(2.0,2.0,hex(ink)).on_press(press)
        .child(rune::icon(icon,17.0).color(hex(ink)).a11y_hidden())
}

fn beacon(size: f32, animate: bool) -> El {
    use rune::{Beat, Easing, Sequence};
    const RIPPLE: &[Beat] = &[
        Beat::new(0.0).scale(0.18),
        Beat::new(2.4).scale(1.12).opacity(0.0).easing(Easing::LINEAR),
    ];
    const PULSE: &[Beat] = &[
        Beat::new(0.0).scale(0.8).opacity(0.75), Beat::new(1.6).scale(1.08),
        Beat::new(3.2).scale(0.8).opacity(0.75),
    ];
    let mut disc = el().key("voice-beacon").size(size,size).center().radius(size/2.0).fill(hex("#281434"));
    for (i, color) in ["#ffc879", "#ff745e", "#ff9ecb"].iter().enumerate() {
        let phase = i as f32 / 3.0;
        let diameter = if animate { size } else { size * (0.18 + 0.94 * phase) };
        let inset = (size - diameter) / 2.0;
        let ring = el().key(format!("voice-ring-{i}")).absolute(inset,inset).size(diameter,diameter)
            .radius(diameter/2.0).border(2.0,hex(color)).origin(0.5,0.5);
        disc = disc.child(if animate { ring.sequence(Sequence::new(RIPPLE).delay(i as f64 * 0.8).repeating()) }
            else { ring.opacity(1.0 - phase) });
    }
    let core = el().size(8.0,8.0).radius(4.0).fill(hex("#fff8d2")).shadow(0.0,8.0,hex("#ff745e")).origin(0.5,0.5);
    disc.child(if animate { core.sequence(Sequence::new(PULSE).repeating()) } else { core })
}

fn controls(s: &State) -> El {
    let c = &s.voice_call;
    let (name, status) = if c.starting.is_some() { ("Hush", "Connecting…") }
        else if c.output > 0.04 && (c.muted || c.output >= c.level) { ("Hush", "Speaking") }
        else if c.muted { ("You", "Muted") }
        else if c.level > 0.04 { ("You", "Speaking") }
        else { ("Hush", "Listening") };
    let compact = crate::responsive::small(s);
    let size = if compact { 34.0 } else { 42.0 };
    let hush = name == "Hush";
    let accent = hex(if hush { "#ffb676" } else { "#79dbff" });
    let slot = el().size(size+8.0,size+8.0).min_w(size+8.0).center().radius((size+8.0)/2.0).a11y_hidden();
    let avatar = if c.starting.is_some() {
        slot.child(beacon(size, s.window_visible && !s.transcript_reduced_motion.get()))
    } else {
        let face = if hush { shell::icon(s,"Ready",size,rune::Color::WHITE) }
            else { shell::avatar(s,size).key("voice-profile") };
        slot.border(1.5,accent).child(face)
    };
    let speaker = col().grow(1.0).min_w(0.0).gap(3.0).role("status")
        .child(text(name).font(TextStyle::new(17.0,600.0)).color(hex("#f4f3fc")))
        .child(row().center_y().gap(7.0).child(el().size(6.0,6.0).radius(3.0).fill(accent))
            .child(text(status).font(TextStyle::new(11.0,400.0)).color(accent)));
    let timer = text(format!("{:02}:{:02}",c.seconds/60,c.seconds%60))
        .font(TextStyle::new(if compact { 15.0 } else { 17.0 },400.0)).color(hex("#e1e0ee"));
    let (label, icon) = if c.muted { ("Unmute", &MUTED) } else { ("Mute", &MIC) };
    let mute = control("voice-mute",label,icon,|s,_| {
        let c=&mut s.voice_call;
        if let Some(stdin)=c.media.as_mut().and_then(|m|m.child.stdin.as_mut()) {
            if writeln!(stdin,"{}",if c.muted{"resume"}else{"mute"}).is_err(){c.fail("Lost voice controls.".into());}
        }
    }).disabled(c.since.is_none());
    row().w_full().center_y().gap(if compact { 6.0 } else { 10.0 }).pt(14.0).px(if compact { 10.0 } else { 16.0 })
        .child(avatar).child(speaker).child(timer).child(mute).child(control("voice-end","End call",&HANG_UP,toggle))
}

pub fn sidebar(s:&State,content:El)->El {
    if !enabled(s) || (!s.voice_call.active() && s.voice_call.error.is_none()){return content;}
    let c=&s.voice_call;let t=s.preferences.theme();
    let mut hub=col().key("voice-hub").w_full();
    if !c.active(){
        hub=hub.padding(10.0).gap(6.0).fill(t.surface).radius(12.0).border(1.0,t.rule);
        if let Some(error)=&c.error{hub=hub.child(crate::proposals::copy(s,error));}
        hub=hub.child(button(t,"voice-dismiss","Dismiss",false,|s,_|s.voice_call.error=None).w_full());
    }else{
        let animate=c.since.is_some()&&!s.transcript_reduced_motion.get()&&s.window_visible;
        let wave=ElementShader::new(include_str!("voice_relay.wgsl")).clock(animate && c.level+c.output>0.0)
            .uniform_f32(c.level).uniform_f32(c.output)
            .uniform_f32(if c.output>=c.level {1.0}else{0.0})
            .uniform_f32(if animate{c.mic_time}else{0.0}).uniform_f32(if animate{c.agent_time}else{0.0})
            .uniform_f32(c.at).uniform_f32(if animate{1.0}else{0.0});
        hub=hub.radius(20.0).clip_rounded(20.0).fill(hex("#222230")).border(1.0,hex("#4b4b57"))
            .child(controls(s)).child(el().key("voice-call-wave").w_full().h(64.0).a11y_hidden().shader(wave));
        if let Some(action)=&c.action {
            hub=hub.child(button(t,"voice-target",action,false,|s,tx|{
                if let Some(session)=s.projects.iter().flat_map(|p|&p.sessions).find(|item|item.thread_id.is_some() && item.thread_id==s.voice_call.target).cloned(){crate::open_thread(s,session,tx);}
            }).w_full().clip_x().disabled(c.target.is_none()));
        }
    }
    col().key("voice-sidebar").h_full().w_full().gap(30.0).child(el().grow(1.0).min_h(0.0).w_full().clip_y().child(content)).child(hub)
}
