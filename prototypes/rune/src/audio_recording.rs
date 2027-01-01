//! Only an explicit quick submit may send after the recording upload succeeds.
use crate::{State, composer::File};
use std::{io::Read, sync::{Arc, mpsc}};
const LIMIT: usize = 10 * 1024 * 1024;
#[derive(Clone)]
pub struct Recording { pub name: String, pub mime: String, pub bytes: Arc<Vec<u8>> }
#[derive(Default)]
pub struct Recorder {
    pub attachment_blocked: bool,
    submit_on_finish: bool,
    pub target: Option<String>, host: Option<Host>, pub retained: Option<Recording>,
    pub uploading: bool, upload: rune::Latest<Result<File, String>>, pub player: Option<crate::audio_playback::Player>,
    pub status: Option<String>,
    pub live: crate::audio_bridge::Snapshot,
    pub preview_recording: Option<Recording>, pub attached_id: Option<String>,
}
impl Recorder {
    pub fn pending(&self) -> bool { self.host.is_some() || self.retained.is_some() || self.uploading }
    pub fn blocks(&self, key: &str) -> bool { self.pending() && self.target.as_deref() == Some(key) }
}
struct Host { child: Option<std::process::Child>, input: Option<mpsc::Sender<crate::audio_bridge::Command>>, result: mpsc::Receiver<Result<Option<Recording>, String>>, completed: Option<Result<Option<Recording>, String>>, updates: crate::audio_bridge::Updates, started: bool }
impl Host {
    fn poll(&mut self) -> Option<Result<Option<Recording>, String>> {
        if self.completed.is_none() { self.completed = self.result.try_recv().ok(); }
        if self.completed.is_none() { return None; }
        match self.child.as_mut()?.try_wait() {
            Ok(Some(status)) if status.success() => self.completed.take(),
            Ok(Some(_)) => Some(Err("Recording companion or WebView2 unavailable. Attach an audio file instead.".into())),
            Err(error) => Some(Err(error.to_string())), Ok(None) => None,
        }
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        self.input.take();
        if let Some(mut child) = self.child.take() { std::thread::spawn(move || {
            for _ in 0..50 { if child.try_wait().ok().flatten().is_some() { return; } std::thread::sleep(std::time::Duration::from_millis(100)); }
            let _ = child.kill(); let _ = child.wait();
        }); }
    }
}
fn block(reader: &mut impl Read, max: usize) -> Result<Vec<u8>, String> {
    let mut size = [0; 8]; reader.read_exact(&mut size).map_err(|e| e.to_string())?;
    let size = u64::from_le_bytes(size); if size == 0 || size > max as u64 { return Err("Invalid recording size".into()); }
    let mut bytes = vec![0; size as usize]; reader.read_exact(&mut bytes).map_err(|e| e.to_string())?; Ok(bytes)
}
fn receive(reader: &mut impl Read) -> Result<Option<Recording>, String> { receive_live(reader,None) }
fn receive_live(reader: &mut impl Read, updates: Option<&crate::audio_bridge::Updates>) -> Result<Option<Recording>, String> {
    // Clean EOF before a packet is an explicit cancel, not an empty recording.
    let mut first = [0]; if reader.read(&mut first).map_err(|e| e.to_string())? == 0 { return Ok(None); }
    let mut reader = first.as_slice().chain(reader);
    #[derive(serde::Deserialize)] #[serde(deny_unknown_fields)] struct Metadata { mime: String }
    let metadata: Metadata = loop {
        let bytes=block(&mut reader,4096)?;
        if let Ok(snapshot)=serde_json::from_slice::<crate::audio_bridge::Snapshot>(&bytes){
            if !snapshot.valid(){return Err("Invalid recording telemetry".into());}
            if let Some(send)=updates{send.publish(snapshot);}continue;
        }
        break serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    };
    let extension = match metadata.mime.as_str() { "audio/webm" => "webm", "audio/ogg" => "ogg", "audio/mp4" => "m4a", _ => return Err("Unsupported recording codec".into()) };
    let bytes = block(&mut reader, LIMIT)?;
    if reader.read(&mut [0]).map_err(|e| e.to_string())? != 0 { return Err("Unexpected recording data".into()); }
    Ok(Some(Recording { name: format!("voice-{}.{}", uuid::Uuid::new_v4(), extension), mime: metadata.mime, bytes: Arc::new(bytes) }))
}
fn launch(light: bool) -> Result<Host, String> {
    #[cfg(not(windows))] { let _ = light; Err("Microphone recording currently requires Windows WebView2. Attach an audio file instead.".into()) }
    #[cfg(windows)] {
        use std::{io::Write, process::{Command, Stdio}};
        let app = std::env::current_exe().map_err(|e| e.to_string())?;
        let directory=app.parent().ok_or("Application directory unavailable")?;
        let bundled=directory.join(format!("{}-audio-recorder.exe",app.file_stem().unwrap_or_default().to_string_lossy()));
        let helper=if bundled.is_file(){bundled}else{directory.join("threaddeck-audio-recorder.exe")};
        let mut child = Command::new(helper).arg("--inline").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
            .map_err(|e| format!("Could not start recording companion: {e}. Attach an audio file instead."))?;
        let mut input = child.stdin.take().ok_or("Recorder lifeline unavailable")?;
        input.write_all(&[u8::from(light)]).map_err(|e| e.to_string())?;
        let mut output = child.stdout.take().ok_or("Recording output unavailable")?;
        let (send, result) = mpsc::channel();let updates=crate::audio_bridge::Updates::default();let update=updates.clone();
        std::thread::spawn(move || { let _ = send.send(receive_live(&mut output,Some(&update))); });
        let(command,commands)=mpsc::channel::<crate::audio_bridge::Command>();
        std::thread::spawn(move||{while let Ok(command)=commands.recv(){let Ok(mut line)=serde_json::to_vec(&command)else{break;};line.push(b'\n');if input.write_all(&line).and_then(|_|input.flush()).is_err(){break;}}});
        Ok(Host { child: Some(child), input: Some(command), result, completed: None, updates, started:false })
    }
}
pub fn can_start(s: &State) -> bool {
    cfg!(windows) && s.conversation_visible() && crate::composer::can_attach(s) && s.controls.supports("audio-prompt") && !s.composer.recording.pending()
        && s.draft_key().is_some_and(|key| !s.composer.blocked(key) && !s.composer.drafts.get(key).is_some_and(|d| d.files.iter().any(|f| f.audio_prompt)))
}
pub fn start(s: &mut State, _: &mut rune::Tx) {
    if !can_start(s) { return; }
    match launch(s.preferences.mode == crate::appearance::Mode::Light) {
        Ok(host) => { s.inline_audio.stop();s.composer.recording = Recorder { target: s.draft_key().cloned(), host: Some(host), live:crate::audio_bridge::Snapshot{state:"starting".into(),..Default::default()}, ..Default::default() }; s.composer.error = None; }
        Err(error) => s.composer.error = Some(error),
    }
}
pub fn discard(s: &mut State, _: &mut rune::Tx) {
    if s.voice_call.active() { s.composer.recording.status=Some("End the voice call before recording a note.".into()); return; }
    if s.composer.recording.uploading { return; } // Never abandon an in-flight acknowledged result.
    s.inline_audio.stop();s.composer.recording = Recorder::default(); s.composer.error = None;
}
pub fn capturing(s:&State)->bool{s.composer.recording.host.is_some()}
pub fn finish(s: &mut State, submit: bool) {
    let r = &s.composer.recording;
    if !capturing(s) || r.target.as_ref() != s.draft_key() || !matches!(r.live.state.as_str(), "recording" | "paused") { return; }
    if r.host.as_ref().and_then(|host| host.input.as_ref()).is_some_and(|input| input.send(crate::audio_bridge::Command::Finish).is_ok()) {
        s.composer.recording.submit_on_finish = submit;
        s.composer.recording.live.state = "finalizing".into();
    }
}
pub fn command(s:&mut State,command:crate::audio_bridge::Command){
    if command.valid(true){if let Some(send)=s.composer.recording.host.as_ref().and_then(|host|host.input.as_ref()){let _=send.send(command);}}
}
pub fn can_retry(s: &State) -> bool {
    let r = &s.composer.recording;
    !s.demo && !s.replay_mode && !s.composer.upload_journal_blocked() && !r.uploading && r.retained.is_some() && s.controls.supports("files") && s.controls.supports("audio-prompt")
        && !s.composer_stale() && !s.composer.uploading
        && r.target.as_deref().is_some_and(|key| s.draft_key().map(String::as_str) == Some(key) && s.draft_store.problem(key).is_none()
            && !s.composer.outgoing.iter().any(|o| o.thread == key && !o.terminal())
            && s.composer.drafts.get(key).is_none_or(|d| d.files.len() < 10 && !d.files.iter().any(|f| f.audio_prompt)))
}
pub fn retry(s: &mut State, _: &mut rune::Tx) { attach(s); }
fn attach(s: &mut State) {
    if !can_retry(s) { s.composer.recording.status = Some("Recording retained locally · return to its draft and resolve connection/capability/draft errors, then Retry attachment".into()); return; }
    let recording = s.composer.recording.retained.clone().expect("checked");
    s.composer.recording.uploading = true; s.composer.error = None;
    s.composer.recording.status = Some("Attaching recording… · Send/Queue unavailable until upload acknowledgement".into());
    s.composer.recording.upload.request((s.port, recording), |(port, recording)| {
        crate::upload_refs::upload(|owner| crate::client::upload_bytes(port, &recording.name, &recording.bytes, owner))
            .and_then(|value| { let mut file: File = serde_json::from_value(value).map_err(|e| e.to_string())?;
                if uuid::Uuid::parse_str(&file.id).is_err() || file.name != recording.name || !file.available { return Err("Invalid recording upload acknowledgement".into()); }
                file.audio_prompt = true;file.size=Some(recording.bytes.len() as u64); Ok(file) })
    });
}
pub fn preview(s: &mut State, _: &mut rune::Tx) {
    let Some(recording) = s.composer.recording.retained.as_ref().or(s.composer.recording.preview_recording.as_ref()).cloned() else { return; };
    crate::inline_audio::play_recording(s,recording);
}
pub fn poll(s: &mut State, tx: &mut rune::Tx) -> bool {
    let mut changed = false;
    if s.draft_key() != s.composer.recording.target.as_ref() || !s.conversation_visible() || s.finder.active {
        s.composer.recording.submit_on_finish = false;
    }
    // Revalidate before dispatching Start: an idle handshake can arrive in the
    // same frame as navigation. A background review tab is not a navigation.
    if capturing(s) && (s.draft_key() != s.composer.recording.target.as_ref() || !s.conversation_visible() || !s.controls.supports("audio-prompt") || s.composer_stale()) {
        s.composer.recording.host = None; s.composer.recording.status = Some("Recording cancelled after navigation or connection/capability change".into()); changed = true;
    } else if let Some(host)=&mut s.composer.recording.host{
        if let Some(snapshot)=host.updates.take(){
            if !host.started && snapshot.state=="idle"{host.started=true;if let Some(send)=&host.input{let _=send.send(crate::audio_bridge::Command::Start);}}
            if s.composer.recording.live.state != "finalizing" || !matches!(snapshot.state.as_str(), "recording" | "paused") {
                s.composer.recording.live=snapshot;changed=true;
            }
        }
    }
    if capturing(s) && s.composer.recording.live.state=="failed" {
        let error=s.composer.recording.live.error.take().unwrap_or_else(||"Recording failed. Check your microphone and try again.".into());
        s.composer.recording.host=None;
        s.composer.error=Some(error);
        tx.focus("record-audio",true);
        changed=true;
    }
    if s.composer.recording.attached_id.as_ref().is_some_and(|id|s.composer.recording.target.as_ref().and_then(|key|s.composer.drafts.get(key)).is_none_or(|draft|!draft.files.iter().any(|f|&f.id==id))){
        s.composer.recording.preview_recording=None;s.composer.recording.attached_id=None;
        if s.inline_audio.key==crate::inline_audio::RECORDING{s.inline_audio.stop();}changed=true;
    }
    let result = s.composer.recording.host.as_mut().and_then(Host::poll);
    if let Some(result) = result {
        s.composer.recording.host = None; changed = true;
        match result { Ok(Some(recording)) => { s.composer.recording.retained = Some(recording); attach(s); },
            Ok(None) => s.composer.recording.status = Some("Recording closed · nothing attached or sent".into()),
            Err(error) => s.composer.error = Some(format!("Recording unavailable: {error}. Nothing attached or sent.")) }
    }
    if let Some(result) = s.composer.recording.upload.take() {
        s.composer.recording.uploading = false; changed = true;
        match result {
            Ok(file) => {
                s.composer.recording.attached_id=Some(file.id.clone());
                let live = &s.composer.recording.live;
                s.composer.pills.outgoing.recordings.insert(file.id.clone(), (live.time, live.peaks.clone()));
                if let Some(target) = s.composer.recording.target.clone() { s.composer.drafts.entry(target).or_default().files.push(file); }
                s.composer.recording.preview_recording=s.composer.recording.retained.take();s.composer.recording.player = None; s.upload_refs.refresh();
                s.composer.recording.status = Some("Recording attached to its original draft · choose Send or Queue separately".into());
                if std::mem::take(&mut s.composer.recording.submit_on_finish) {
                    let delivery = if crate::chat_header::working(s) { "queue" } else { "send" };
                    crate::composer::send(s, tx, delivery);
                } else if s.draft_key()==s.composer.recording.target.as_ref(){tx.focus(format!("{}-play",crate::inline_audio::RECORDING),true);}
            }
            Err(error) => { s.composer.error = Some(format!("Recording not attached: {error}. Bytes retained locally; Retry attachment creates a new protected upload, never sends."));
                s.composer.recording.status = Some("Recording retained locally · preview, retry attachment or discard · closing requires discard".into()); }
        }
    }
    // A failed or deferred upload must never turn a later Retry into a send.
    if !capturing(s) && !s.composer.recording.uploading { s.composer.recording.submit_on_finish = false; }
    if let Some(player) = &mut s.composer.recording.player { if let Some(event) = player.poll() { changed = true; match event {
        crate::audio_playback::Event::Ready | crate::audio_playback::Event::Update(_) => {}, crate::audio_playback::Event::Closed => s.composer.recording.player = None,
        crate::audio_playback::Event::Failed(error) => { s.composer.error = Some(error); s.composer.recording.player = None; }
    } } }
    if s.composer.recording.host.is_some() || s.composer.recording.uploading || s.composer.recording.player.is_some() { tx.wake_after(std::time::Duration::from_millis(100)); }
    changed
}
pub fn view(s:&State)->rune::El{
    use rune::{TextStyle,col,el,row,text};
    use crate::inline_audio::{button,clock,player,RECORDING};
    let r=&s.composer.recording;let t=s.preferences.theme();let font=|size|TextStyle::new(size,400.0).lh(size*1.55);
    let current=s.draft_key()==r.target.as_ref();
    let mut out=col().key("inline-recorder").w_full().px(14.0).pb(8.0).gap(4.0);
    if r.host.is_some()&&current{
        let starting=r.live.state=="starting"||r.live.state=="idle";let paused=r.live.state=="paused";let live=matches!(r.live.state.as_str(),"recording"|"paused");
        let background = if s.preferences.mode == crate::appearance::Mode::Light {
            crate::appearance::mix(t.text, t.row, 0.04)
        } else { t.row };
        let mut capture=row().key("recording-controls").role("group").label("Audio recording").w_full().min_h(56.0).padding(6.0).gap(8.0).center_y().radius(32.0).fill(background)
            .child(button(s,"discard-recording".into(),"Discard recording","Trash2",false,false,discard));
        if starting{capture=capture.child(text("Waiting for microphone permission…").role("status").font(font(11.0)).color(t.muted).grow(1.0).min_w(0.0).truncate());}
        else{
            capture=capture.child(el().grow(1.0).min_w(40.0).child(crate::voice_ui::ribbon(s)))
                .child(text(clock(r.live.time)).key("recording-time").role("timer").label("Recording duration").font(font(11.0)).color(if live&&!paused{t.ink}else{t.muted}).min_w(33.0))
                .child(button(s,"pause-recording".into(),if paused{"Resume recording"}else{"Pause recording"},if paused{"Mic"}else{"Pause"},false,!live,|s,_|command(s,crate::audio_bridge::Command::TogglePause)))
                .child(button(s,"finish-recording".into(),"Finish and attach recording · Ctrl+Enter to send instead","ArrowUp",true,!live,|s,_|finish(s,false)));
        }
        out=out.child(capture).child(text(match r.live.state.as_str(){"paused"=>"Recording paused","finalizing"=>"Finalizing recording…","transferring"=>"Attaching recording…","failed"=>"Recording failed · discard and try again",_=>""}).role("status").font(font(10.0)).color(t.muted));
        if let Some(error)=&r.live.error{out=out.child(text(error).role("alert").font(font(11.0)).color(t.danger).w_full().wrap());}
        return out;
    }
    if current&&(r.retained.is_some()||r.preview_recording.is_some()){
        out=out.child(player(s,RECORDING,"recording",r.live.time,&r.live.peaks,el(),preview));
        let mut status=row().w_full().gap(10.0).center_y().child(text(if r.uploading{"Attaching recording…"}else if r.retained.is_some(){"Recording not attached"}else{"Ready to send"}).role("status").font(font(10.0)).color(t.muted));
        if r.retained.is_some(){status=status.child(el().key("retry-recording").role("button").label("Retry recording attachment").focusable(true).min_h(30.0).focus_ring(2.0,3.0,t.ink).disabled(!can_retry(s)).child(text("Retry attachment").font(font(10.0)).color(t.ink)).on_press(retry))
            .child(button(s,"discard-recording".into(),"Discard local recording","Trash2",false,r.uploading,discard));}
        return out.child(status);
    }
    if let Some(status)=&r.status{if r.pending(){return out.child(text(status).role("status").font(font(11.0)).color(t.muted).w_full().wrap()).child(button(s,"discard-recording".into(),"Discard local recording","Trash2",false,r.uploading,discard));}}
    el()
}
#[cfg(test)] mod tests {
    use super::*;
    fn packet(metadata: &[u8], bytes: &[u8]) -> Vec<u8> { [(metadata.len() as u64).to_le_bytes().as_slice(), metadata, (bytes.len() as u64).to_le_bytes().as_slice(), bytes].concat() }
    #[test] fn live_capture_telemetry_does_not_replace_or_upload_the_recording() {
        let updates=crate::audio_bridge::Updates::default();
        let state=serde_json::to_vec(&crate::audio_bridge::Snapshot{state:"paused".into(),time:3.0,peaks:vec![0.2],..Default::default()}).unwrap();
        let bytes=[(state.len()as u64).to_le_bytes().as_slice(),&state,&packet(br#"{"mime":"audio/webm"}"#,b"local recording")].concat();
        let result=receive_live(&mut bytes.as_slice(),Some(&updates)).unwrap().unwrap();
        assert_eq!(result.bytes.as_slice(),b"local recording");assert_eq!(updates.take().unwrap().state,"paused");
    }
    #[test] fn microphone_handshake_checks_the_visible_draft_before_starting() {
        for hidden in [true,false] {
            let mut s=crate::initial();s.thread=Some("fixture".into());s.transcript_stale=false;
            s.catch_up.tab_open=true;s.catch_up.visible=hidden;
            s.controls.info=Some(serde_json::from_value(serde_json::json!({"protocol":1,"actor":"local-operator","capabilities":["audio-prompt"]})).unwrap());
            let(send,commands)=mpsc::channel();let(_,result)=mpsc::channel();
            let updates=crate::audio_bridge::Updates::default();
            updates.publish(crate::audio_bridge::Snapshot{state:"idle".into(),..Default::default()});
            s.composer.recording=Recorder{target:s.draft_key().cloned(),host:Some(Host{child:None,input:Some(send),result,completed:None,updates:updates.clone(),started:false}),..Default::default()};
            let mut rt=rune::Runtime::new(s,|s:&State,_|view(s),(700.0,250.0),rune::Env::default());
            rt.update(|s,tx|{poll(s,tx);});
            assert_eq!(capturing(&rt.state),!hidden);
            assert_eq!(matches!(commands.try_recv(),Ok(crate::audio_bridge::Command::Start)),!hidden);
            if !hidden {
                updates.publish(crate::audio_bridge::Snapshot{state:"failed".into(),error:Some("Permission denied".into()),..Default::default()});
                rt.update(|s,tx|{poll(s,tx);});
                assert_eq!(rt.state.composer.error.as_deref(),Some("Permission denied"));
            }
            assert!(!rt.state.composer.recording.pending());assert!(rt.state.composer.outgoing.is_empty());
        }
    }
    #[test] fn recording_shortcuts_finish_only_the_current_clip_and_wait_for_upload() {
        let mut s = crate::initial();
        s.thread = Some("fixture".into());
        s.demo = false;
        s.transcript_stale = false;
        s.controls.info = Some(serde_json::from_value(serde_json::json!({"protocol":1,"actor":"local-operator","capabilities":["files","audio-prompt"]})).unwrap());
        s.composer = crate::composer::Composer::new(true);
        s.composer.drafts.insert("fixture".into(), Default::default());
        let (send, commands) = mpsc::channel();
        let (_, result) = mpsc::channel();
        s.composer.recording = Recorder { target: s.draft_key().cloned(), host: Some(Host {
            child: None, input: Some(send), result, completed: None, updates: Default::default(), started: true,
        }), ..Default::default() };
        let mut rt = rune::Runtime::new(s, crate::ui::view, (1200.0,800.0), rune::Env::default());
        rt.on_key = Some(crate::shell::input_key);
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus("composer-fixture", true));
        rt.frame(0.0);
        let press = |rt: &mut rune::Runtime<State>| {
            rt.key(rune::KeyEvent { key: rune::Key::Command('r'), mods: rune::Mods { ctrl: true, cmd: true, ..Default::default() } });
            rt.frame(0.0);
        };
        for state in ["recording", "starting", "finalizing", "paused"] {
            rt.state.composer.recording.live.state = state.into();
            assert!(capturing(&rt.state));
            press(&mut rt);
            assert_eq!(matches!(commands.try_recv(), Ok(crate::audio_bridge::Command::Finish)), matches!(state, "paused" | "recording"), "{state}");
            assert!(!rt.state.composer.recording.submit_on_finish);
        }
        rt.state.composer.recording.live.state = "paused".into();
        let submit = rune::KeyEvent { key: rune::Key::Enter, mods: rune::Mods { ctrl: true, cmd: true, ..Default::default() } };
        rt.key(submit.clone());
        rt.key(submit);
        rt.frame(0.0);
        assert!(matches!(commands.try_recv(), Ok(crate::audio_bridge::Command::Finish)));
        assert!(commands.try_recv().is_err());
        assert!(rt.state.composer.recording.submit_on_finish);
        assert!(rt.state.composer.outgoing.is_empty());
        rt.state.composer.recording.live.state = "recording".into();
        rt.state.composer.recording.target = Some("other".into());
        press(&mut rt);
        assert!(commands.try_recv().is_err());
        rt.update(|s,tx| { poll(s,tx); });
        assert!(!rt.state.composer.recording.submit_on_finish);
        assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test] fn native_capture_buttons_only_control_local_media() {
        use rune::{Env,Runtime};
        let mut s=crate::initial();s.demo=true;
        let target=s.draft_key().cloned();
        let(send,commands)=mpsc::channel();let(_,result)=mpsc::channel();
        s.composer.recording=Recorder{target,host:Some(Host{child:None,input:Some(send),result,completed:None,updates:Default::default(),started:true}),live:crate::audio_bridge::Snapshot{state:"recording".into(),time:12.0,peaks:vec![0.4],..Default::default()},..Default::default()};
        let mut rt=Runtime::new(s,|s:&State,_|view(s),(700.0,250.0),Env::new(true,1.0));rt.frame(0.0);
        for(key,expected)in[("pause-recording","togglepause"),("finish-recording","finish")]{
            let(x,y)=rt.find(key).unwrap();rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
            assert_eq!(serde_json::to_value(commands.try_recv().unwrap()).unwrap()["command"],expected);
        }
        assert!(rt.state.composer.outgoing.is_empty());assert!(rt.state.composer.recording.retained.is_none());
        let(x,y)=rt.find("discard-recording").unwrap();rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        assert!(!rt.state.composer.recording.pending());
    }
    #[test] fn capture_output_is_bounded_typed_complete_and_has_no_app_identity() {
        let bytes = packet(br#"{"mime":"audio/webm"}"#, b"generated");
        let recording = receive(&mut bytes.as_slice()).unwrap().unwrap(); assert_eq!(*recording.bytes, b"generated"); assert!(recording.name.ends_with(".webm"));
        for bad in [packet(br#"{"mime":"text/html"}"#, b"x"), packet(br#"{"mime":"audio/webm","path":"c:/x"}"#, b"x"), packet(br#"{"mime":"audio/webm"}"#, b""), [bytes.clone(), bytes.clone()].concat(), bytes[..bytes.len()-1].to_vec(), vec![1]] { assert!(receive(&mut bad.as_slice()).is_err()); }
        assert!(receive(&mut [].as_slice()).unwrap().is_none());
        assert!(block(&mut (LIMIT as u64 + 1).to_le_bytes().as_slice(), LIMIT).is_err());
    }
    #[test] fn retained_recording_blocks_only_its_original_draft() {
        let recorder = Recorder { target: Some("original".into()), retained: Some(Recording { name: "voice.webm".into(), mime: "audio/webm".into(), bytes: Arc::new(vec![1]) }), ..Default::default() };
        assert!(recorder.blocks("original")); assert!(!recorder.blocks("other"));
    }
    #[test] fn closing_never_discards_unattached_bytes_or_inflight_uploads() {
        let mut s = crate::initial();
        s.composer.recording = Recorder { target: Some("original".into()), retained: Some(Recording { name: "voice.webm".into(), mime: "audio/webm".into(), bytes: Arc::new(vec![1]) }), ..Default::default() };
        assert!(!crate::draft_store::flush(&mut s)); assert!(s.composer.recording.retained.is_some());
        s.composer.recording.retained = None; s.composer.recording.uploading = true;
        assert!(!crate::draft_store::flush(&mut s)); assert!(s.composer.recording.uploading);
    }
}
