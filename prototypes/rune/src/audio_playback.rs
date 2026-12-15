//! Explicit bounded published-attachment playback in a separate trusted host.
//! No remote URL, draft, backend port or IPC enters that host.
pub const LIMIT: usize = 50 * 1024 * 1024;
pub fn mime(name: &str, supplied: Option<&str>) -> Option<&'static str> {
    let supplied = supplied.unwrap_or("").split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let kind = if supplied.is_empty() || supplied == "application/octet-stream" {
        match name.rsplit('.').next()?.to_ascii_lowercase().as_str() {
            "ogg" | "oga" | "opus" => "audio/ogg", "mp3" => "audio/mpeg", "wav" => "audio/wav",
            "m4a" => "audio/mp4", "webm" => "audio/webm", "flac" => "audio/flac", _ => return None,
        }
    } else { supplied.as_str() };
    match kind { "audio/ogg" | "audio/opus" | "application/ogg" => Some("audio/ogg"),
        "audio/mpeg" | "audio/mp3" => Some("audio/mpeg"), "audio/wav" | "audio/x-wav" => Some("audio/wav"),
        "audio/mp4" | "audio/x-m4a" => Some("audio/mp4"), "audio/webm" => Some("audio/webm"), "audio/flac" => Some("audio/flac"), _ => None }
}
pub enum Event { Ready, Closed, Failed(String) }
pub struct Player { child: Option<std::process::Child>, shutdown: Option<std::sync::mpsc::Sender<()>>, ready: std::sync::mpsc::Receiver<()> }
impl Drop for Player {
    fn drop(&mut self) {
        if let Some(stop) = self.shutdown.take() { let _ = stop.send(()); }
        if let Some(mut child) = self.child.take() {
            std::thread::spawn(move || {
                for _ in 0..50 { if child.try_wait().ok().flatten().is_some() { return; } std::thread::sleep(std::time::Duration::from_millis(100)); }
                let _ = child.kill(); let _ = child.wait();
            });
        }
    }
}
impl Player {
    pub fn poll(&mut self) -> Option<Event> {
        match self.child.as_mut()?.try_wait() {
            Ok(Some(code)) => Some(if code.success() { Event::Closed } else { Event::Failed("Audio companion or WebView2 unavailable. Retry playback or download the attachment.".into()) }),
            Ok(None) => self.ready.try_recv().ok().map(|_| Event::Ready),
            Err(error) => Some(Event::Failed(format!("Could not inspect audio player: {error}"))),
        }
    }
}
pub fn launch(bytes: Vec<u8>, mime: &str, preferences: &crate::appearance::Preferences, waveform: Option<String>) -> Result<Player, String> {
    if bytes.is_empty() || bytes.len() > LIMIT || self::mime("", Some(mime)) != Some(mime) { return Err("Audio must be a supported nonempty file up to 50 MiB. Download remains available.".into()); }
    #[cfg(not(windows))]
    { let _ = (bytes, preferences, waveform); Err("Native audio playback currently requires Windows WebView2. Download remains available.".into()) }
    #[cfg(windows)]
    {
        use std::{io::{Read, Write}, process::{Command, Stdio}, sync::{Mutex, mpsc}};
        static ACTIVE: Mutex<Option<mpsc::Sender<()>>> = Mutex::new(None);
        let app = std::env::current_exe().map_err(|e| e.to_string())?;
        let directory=app.parent().ok_or("Application directory unavailable")?;
        // Versioned companions keep existing client/player windows untouched.
        let bundled=directory.join(format!("{}-audio-player.exe",app.file_stem().unwrap_or_default().to_string_lossy()));
        let helper=if bundled.is_file(){bundled}else{directory.join("threaddeck-audio-player.exe")};
        let mut child = Command::new(helper).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
            .map_err(|e| format!("Could not start audio companion: {e}. Download remains available."))?;
        let mut input = child.stdin.take().ok_or("Audio input unavailable")?;
        let output = child.stdout.take().ok_or("Audio acknowledgement unavailable")?;
        let (ack, ready) = mpsc::channel();
        std::thread::spawn(move || { let mut bytes = [0; 6]; if output.take(6).read_exact(&mut bytes).is_ok() && bytes == *b"ready\n" { let _ = ack.send(()); } });
        let (shutdown, stop) = mpsc::channel();
        let waveform = waveform.filter(|s| s.len() <= 344 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b)));
        let t=preferences.theme();
        let css=|c:rune::Color|format!("#{:02x}{:02x}{:02x}{:02x}",(rune::color::srgb_encode(c.r)*255.0).round().clamp(0.0,255.0)as u8,(rune::color::srgb_encode(c.g)*255.0).round().clamp(0.0,255.0)as u8,(rune::color::srgb_encode(c.b)*255.0).round().clamp(0.0,255.0)as u8,(c.a*255.0).round().clamp(0.0,255.0)as u8);
        let theme:std::collections::BTreeMap<_,_>=[("surface",t.surface),("row",t.row),("text",t.text),("muted",t.muted),("subtle",t.subtle),("accent",t.accent),("ink",t.ink),("ground",t.ground),("hover",t.hover),("rule",t.rule)].into_iter().map(|(key,value)|(key,css(value))).collect();
        let metadata = serde_json::to_vec(&serde_json::json!({"mime":mime,"light":preferences.mode==crate::appearance::Mode::Light,"waveform":waveform,"theme":theme})).map_err(|e| e.to_string())?;
        if let Ok(mut active) = ACTIVE.lock() { if let Some(previous) = active.replace(shutdown.clone()) { let _ = previous.send(()); } }
        std::thread::spawn(move || {
            let _ = input.write_all(&(metadata.len() as u64).to_le_bytes()).and_then(|_| input.write_all(&metadata))
                .and_then(|_| input.write_all(&(bytes.len() as u64).to_le_bytes())).and_then(|_| input.write_all(&bytes));
            let _ = stop.recv();
        });
        Ok(Player { child: Some(child), shutdown: Some(shutdown), ready })
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn explicit_mime_takes_precedence_over_extension() {
        for (name, kind) in [("a.OPUS", "audio/ogg"), ("a.mp3", "audio/mpeg"), ("a.wav", "audio/wav"), ("a.m4a", "audio/mp4"), ("a.webm", "audio/webm"), ("a.flac", "audio/flac")] { assert_eq!(mime(name, None), Some(kind)); }
        assert_eq!(mime("a.ogg", Some("text/html")), None); assert_eq!(mime("a.ogg.html", None), None);
        assert_eq!(mime("a", Some("AUDIO/OPUS; codecs=opus")), Some("audio/ogg"));
        assert_eq!(mime("a.wav", Some("application/octet-stream")), Some("audio/wav"));
        assert!(launch(vec![], "audio/wav", &Default::default(), None).is_err());
    }
}
