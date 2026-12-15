//! Capture bytes remain local until explicit Attach; no implicit Send or Queue.
use crate::{State, composer::File};
use std::{io::Read, sync::{Arc, mpsc}};
const LIMIT: usize = 10 * 1024 * 1024;
#[derive(Clone)]
pub struct Recording { pub name: String, pub mime: String, pub bytes: Arc<Vec<u8>> }
#[derive(Default)]
pub struct Recorder {
    pub target: Option<String>, host: Option<Host>, pub retained: Option<Recording>,
    pub uploading: bool, upload: rune::Latest<Result<File, String>>, pub player: Option<crate::audio_playback::Player>,
    pub status: Option<String>,
}
impl Recorder {
    pub fn pending(&self) -> bool { self.host.is_some() || self.retained.is_some() || self.uploading }
    pub fn blocks(&self, key: &str) -> bool { self.pending() && self.target.as_deref() == Some(key) }
}
struct Host { child: Option<std::process::Child>, input: Option<std::process::ChildStdin>, result: mpsc::Receiver<Result<Option<Recording>, String>>, completed: Option<Result<Option<Recording>, String>> }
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
fn receive(reader: &mut impl Read) -> Result<Option<Recording>, String> {
    // Clean EOF before a packet is an explicit cancel, not an empty recording.
    let mut first = [0]; if reader.read(&mut first).map_err(|e| e.to_string())? == 0 { return Ok(None); }
    let mut reader = first.as_slice().chain(reader);
    #[derive(serde::Deserialize)] #[serde(deny_unknown_fields)] struct Metadata { mime: String }
    let metadata: Metadata = serde_json::from_slice(&block(&mut reader, 1024)?).map_err(|e| e.to_string())?;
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
        let helper = app.parent().ok_or("Application directory unavailable")?.join("threaddeck-audio-recorder.exe");
        let mut child = Command::new(helper).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
            .map_err(|e| format!("Could not start recording companion: {e}. Attach an audio file instead."))?;
        let mut input = child.stdin.take().ok_or("Recorder lifeline unavailable")?;
        input.write_all(&[u8::from(light)]).map_err(|e| e.to_string())?;
        let mut output = child.stdout.take().ok_or("Recording output unavailable")?;
        let (send, result) = mpsc::channel(); std::thread::spawn(move || { let _ = send.send(receive(&mut output)); });
        Ok(Host { child: Some(child), input: Some(input), result, completed: None })
    }
}
pub fn can_start(s: &State) -> bool {
    cfg!(windows) && crate::composer::can_attach(s) && s.controls.supports("audio-prompt") && !s.composer.recording.pending()
        && s.draft_key().is_some_and(|key| !s.composer.blocked(key) && !s.composer.drafts.get(key).is_some_and(|d| d.files.iter().any(|f| f.audio_prompt)))
}
pub fn start(s: &mut State, _: &mut rune::Tx) {
    if !can_start(s) { return; }
    match launch(s.preferences.mode == crate::appearance::Mode::Light) {
        Ok(host) => { s.composer.recording = Recorder { target: s.draft_key().cloned(), host: Some(host), status: Some("Recorder opened separately · press Start recording there; Attach never sends".into()), ..Default::default() }; s.composer.error = None; }
        Err(error) => s.composer.error = Some(error),
    }
}
pub fn discard(s: &mut State, _: &mut rune::Tx) {
    if s.composer.recording.uploading { return; } // Never abandon an in-flight acknowledged result.
    s.composer.recording = Recorder::default(); s.composer.error = None;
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
    let Some(recording) = &s.composer.recording.retained else { return; };
    match crate::audio_playback::launch(recording.bytes.as_ref().clone(), &recording.mime, &s.preferences, None) {
        Ok(player) => s.composer.recording.player = Some(player), Err(error) => s.composer.error = Some(error),
    }
}
pub fn poll(s: &mut State, tx: &mut rune::Tx) -> bool {
    let mut changed = false;
    // Never leave a hidden recording active after switching drafts or losing the
    // capability. Completed local bytes and in-flight uploads keep their target.
    if s.composer.recording.host.is_some() && (s.draft_key() != s.composer.recording.target.as_ref() || s.plugins.visible || s.proposals.visible || s.schedules.visible || s.catch_up.tab_open || !s.controls.supports("audio-prompt") || s.composer_stale()) {
        s.composer.recording.host = None; s.composer.recording.status = Some("Recording cancelled after navigation or connection/capability change".into()); changed = true;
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
                if let Some(target) = s.composer.recording.target.clone() { s.composer.drafts.entry(target).or_default().files.push(file); }
                s.composer.recording.retained = None; s.composer.recording.player = None; s.upload_refs.refresh();
                s.composer.recording.status = Some("Recording attached to its original draft · choose Send or Queue separately".into());
            }
            Err(error) => { s.composer.error = Some(format!("Recording not attached: {error}. Bytes retained locally; Retry attachment creates a new protected upload, never sends."));
                s.composer.recording.status = Some("Recording retained locally · preview, retry attachment or discard · closing requires discard".into()); }
        }
    }
    if let Some(player) = &mut s.composer.recording.player { if let Some(event) = player.poll() { changed = true; match event {
        crate::audio_playback::Event::Ready => {}, crate::audio_playback::Event::Closed => s.composer.recording.player = None,
        crate::audio_playback::Event::Failed(error) => { s.composer.error = Some(error); s.composer.recording.player = None; }
    } } }
    if s.composer.recording.host.is_some() || s.composer.recording.uploading || s.composer.recording.player.is_some() { tx.wake_after(std::time::Duration::from_millis(100)); }
    changed
}
#[cfg(test)] mod tests {
    use super::*;
    fn packet(metadata: &[u8], bytes: &[u8]) -> Vec<u8> { [(metadata.len() as u64).to_le_bytes().as_slice(), metadata, (bytes.len() as u64).to_le_bytes().as_slice(), bytes].concat() }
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
