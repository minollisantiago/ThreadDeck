//! Fixed trusted capture UI; no backend, URLs, paths, draft IDs or upload IDs.
#![forbid(unsafe_code)]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[path="../audio_bridge.rs"] mod audio_bridge;
#[cfg(any(windows, test))]
const LIMIT: usize = 10 * 1024 * 1024;
#[cfg(windows)]
const URL: &str = "http://threaddeck-recorder.localhost/recorder";
#[cfg(any(windows, test))]
const CSP: &str = "default-src 'none'; script-src 'nonce-threaddeck-recorder'; style-src 'unsafe-inline'; media-src blob:; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";
#[cfg(any(windows, test))]
#[derive(serde::Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Message { Permission, Begin { mime: String }, Chunk { bytes: Vec<u8> }, Finish, Cancel }
#[cfg(any(windows, test))]
#[derive(Default)]
struct Capture { mime: Option<String>, bytes: Vec<u8>, finished: bool }
#[cfg(any(windows, test))]
impl Capture {
    fn accept(&mut self, body: &str) -> Result<Option<(String, Vec<u8>)>, String> {
        if body.len() > 80_000 || self.finished { return Err("Invalid recording message".into()); }
        let message: Message = serde_json::from_str(body).map_err(|e| e.to_string())?;
        match message {
            Message::Begin { mime } if self.mime.is_none() && ["audio/ogg", "audio/webm", "audio/mp4"].contains(&mime.as_str()) => self.mime = Some(mime),
            Message::Chunk { bytes } if self.mime.is_some() && !bytes.is_empty() && bytes.len() <= 16_384 && self.bytes.len() + bytes.len() <= LIMIT => self.bytes.extend(bytes),
            Message::Finish if self.mime.is_some() && !self.bytes.is_empty() => {
                self.finished = true;
                return Ok(Some((self.mime.take().expect("checked"), std::mem::take(&mut self.bytes))));
            }
            _ => return Err("Invalid recording sequence or size".into()),
        }
        Ok(None)
    }
}
fn main() {
    #[cfg(windows)]
    if let Err(error) = run() { eprintln!("Audio recorder: {error}"); std::process::exit(1); }
    #[cfg(not(windows))]
    { eprintln!("Audio recording requires Windows WebView2"); std::process::exit(1); }
}
#[cfg(windows)]
fn run() -> Result<(), String> {
    use std::{borrow::Cow, io::{Read, Write}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}};
    use tao::{event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, window::WindowBuilder, platform::run_return::EventLoopExtRunReturn};
    use wry::{WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows, WebContext, PermissionKind, PermissionResponse, NewWindowResponse, http::Response};
    let mut input = std::io::stdin(); let mut configuration = [0; 1]; input.read_exact(&mut configuration).map_err(|e| e.to_string())?;
    if configuration[0] > 1 { return Err("Invalid recording configuration".into()); }
    let inline=std::env::args().any(|arg|arg=="--inline");
    let html = include_str!("../audio-recorder.html").replace("/*LIGHT*/false", if configuration[0] == 1 { "true" } else { "false" }).replace("/*INLINE*/false",if inline{"true"}else{"false"});
    let profile = tempfile::Builder::new().prefix("threaddeck-recorder-private-").tempdir().map_err(|e| e.to_string())?;
    enum EngineEvent{Command(audio_bridge::Command),Close(bool)}
    let mut event_loop = EventLoopBuilder::<EngineEvent>::with_user_event().build(); let proxy = event_loop.create_proxy();
    let lifeline = proxy.clone(); std::thread::spawn(move || {
        let mut input=std::io::BufReader::new(input);
        if inline{while let Ok(Some(command))=audio_bridge::read_command(&mut input,true){if lifeline.send_event(EngineEvent::Command(command)).is_err(){return;}}}else{let _=input.read(&mut[0]);}
        let _ = lifeline.send_event(EngineEvent::Close(false));
    });
    let window = WindowBuilder::new().with_title("ThreadDeck — record audio prompt")
        .with_visible(!inline).with_inner_size(tao::dpi::LogicalSize::new(640., 400.)).build(&event_loop).map_err(|e| e.to_string())?;
    let mut context = WebContext::new(Some(profile.path().to_path_buf()));
    let permission = Arc::new(AtomicBool::new(false)); let requested = permission.clone();let native_permission=permission.clone();
    let capture = Mutex::new(Capture::default()); let navigation = AtomicBool::new(true); let close = proxy.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut context).with_devtools(false).with_clipboard(false).with_autoplay(false).with_incognito(true)
        .with_default_context_menus(false).with_browser_extensions_enabled(false).with_general_autofill_enabled(false)
        .with_additional_browser_args("--disable-background-networking --no-pings --disable-features=Prerender2,SpeculationRulesPrefetch")
        .with_navigation_handler(move |url| url == URL && navigation.swap(false, Ordering::SeqCst))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny).with_download_started_handler(|_, _| false)
        .with_permission_handler(move |kind| if matches!(kind, PermissionKind::Microphone) && permission.swap(false, Ordering::SeqCst) { if inline{PermissionResponse::Allow}else{PermissionResponse::Default} } else { PermissionResponse::Deny })
        .with_ipc_handler(move |request| {
            // IPC is exclusive to this one immutable trusted document. There is no
            // arbitrary navigation, script input, backend API or app operation.
            if request.uri().to_string() != URL { let _ = close.send_event(EngineEvent::Close(true)); return; }
            let body = request.body();
            if body == "{\"action\":\"cancel\"}" { let _ = close.send_event(EngineEvent::Close(false)); return; }
            if body == "{\"action\":\"permission\"}" { if !inline{requested.store(true, Ordering::SeqCst);} return; }
            if inline && body.len()<=4096 {
                if let Ok(snapshot)=serde_json::from_str::<audio_bridge::Snapshot>(body){let _=audio_bridge::write_snapshot(&snapshot);return;}
            }
            let result = capture.lock().map_err(|_| "Capture unavailable".to_owned()).and_then(|mut capture| capture.accept(body));
            match result {
                Ok(Some((mime, bytes))) => {
                    let metadata = serde_json::to_vec(&serde_json::json!({"mime":mime})).expect("fixed metadata");
                    let mut output = std::io::stdout().lock();
                    let result = output.write_all(&(metadata.len() as u64).to_le_bytes()).and_then(|_| output.write_all(&metadata))
                        .and_then(|_| output.write_all(&(bytes.len() as u64).to_le_bytes())).and_then(|_| output.write_all(&bytes)).and_then(|_| output.flush());
                    let _ = close.send_event(EngineEvent::Close(result.is_err()));
                }
                Ok(None) => {}, Err(_) => { let _ = close.send_event(EngineEvent::Close(true)); }
            }
        })
        .with_custom_protocol("threaddeck-recorder".into(), move |_, request| {
            let page = request.method() == "GET" && request.uri().path() == "/recorder";
            Response::builder().status(if page { 200 } else { 403 }).header("Content-Type", "text/html; charset=utf-8")
                .header("Content-Security-Policy", CSP).header("Permissions-Policy", "camera=(), geolocation=(), display-capture=()")
                .header("Referrer-Policy", "no-referrer").header("X-Content-Type-Options", "nosniff").header("Cache-Control", "no-store")
                .header("X-DNS-Prefetch-Control", "off").body(Cow::Owned(if page { html.as_bytes().to_vec() } else { vec![] })).expect("constant headers")
        }).build(&window).map_err(|e| e.to_string())?;
    threaddeck_html_windows::deny_recorder_network(&webview.webview(), &webview.environment())?;
    webview.load_url(URL).map_err(|e| e.to_string())?;
    let mut failed = false;
    event_loop.run_return(|event, _, control| {
        *control = ControlFlow::Wait;
        match event {
            Event::UserEvent(EngineEvent::Command(command))=>{
                if matches!(command,audio_bridge::Command::Start){native_permission.store(true,Ordering::SeqCst);}
                if let Ok(json)=serde_json::to_string(&command){let _=webview.evaluate_script(&format!("window.nativeRecorder({json})"));}
            }
            Event::UserEvent(EngineEvent::Close(error)) => { failed = error; *control = ControlFlow::Exit; },
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *control = ControlFlow::Exit, _ => {} }
    });
    drop(webview); drop(context); drop(window); drop(profile);
    if failed { Err("Invalid or interrupted recording transfer".into()) } else { Ok(()) }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn strict_one_shot_bounded_capture_protocol() {
        let mut capture = Capture::default();
        for message in [r#"{"action":"chunk","bytes":[1]}"#, r#"{"action":"finish"}"#, r#"{"action":"begin","mime":"text/html"}"#, r#"{"action":"begin","mime":"audio/webm","url":"https://example.com"}"#] { assert!(capture.accept(message).is_err()); }
        capture.accept(r#"{"action":"begin","mime":"audio/webm"}"#).unwrap();
        assert!(capture.accept(r#"{"action":"begin","mime":"audio/ogg"}"#).is_err());
        assert!(capture.accept(&serde_json::json!({"action":"chunk","bytes":vec![0;16_385]}).to_string()).is_err());
        capture.accept(r#"{"action":"chunk","bytes":[0,1,255]}"#).unwrap();
        let (mime, bytes) = capture.accept(r#"{"action":"finish"}"#).unwrap().unwrap();
        assert_eq!(mime, "audio/webm"); assert_eq!(bytes, [0,1,255]);
        assert!(capture.accept(r#"{"action":"finish"}"#).is_err());
        assert!(CSP.contains("connect-src 'none'")); assert!(!CSP.contains("unsafe-eval"));
    }
    #[test] fn total_capture_cannot_exceed_ten_mib() {
        let mut capture = Capture::default(); capture.accept(r#"{"action":"begin","mime":"audio/ogg"}"#).unwrap();
        let chunk = serde_json::json!({"action":"chunk","bytes":vec![0;16_384]}).to_string();
        for _ in 0..640 { capture.accept(&chunk).unwrap(); }
        assert_eq!(capture.bytes.len(), LIMIT); assert!(capture.accept(&chunk).is_err());
    }
}
