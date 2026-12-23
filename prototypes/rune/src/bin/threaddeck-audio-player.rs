//! Trusted fixed media UI. Never accepts HTML/JS/URLs; no backend or app IPC.
#![forbid(unsafe_code)]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[path="../audio_bridge.rs"] mod audio_bridge;
#[cfg(any(windows, test))]
use std::io::Read;
#[cfg(any(windows, test))]
const LIMIT: usize = 50 * 1024 * 1024;
#[cfg(windows)]
const URL: &str = "http://threaddeck-audio.localhost/player";
#[cfg(any(windows, test))]
const CSP: &str = "default-src 'none'; script-src 'nonce-threaddeck-audio'; style-src 'unsafe-inline'; media-src http://threaddeck-audio.localhost/audio; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";
#[cfg(any(windows, test))]
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Metadata { mime: String, light: bool, waveform: Option<String>, #[serde(default)] theme: Option<std::collections::BTreeMap<String,String>>, #[serde(default)] inline: bool }
#[cfg(any(windows, test))]
fn block(reader: &mut impl Read, max: usize) -> Result<Vec<u8>, String> {
    let mut size = [0; 8]; reader.read_exact(&mut size).map_err(|e| e.to_string())?;
    let size = u64::from_le_bytes(size); if size == 0 || size > max as u64 { return Err("Invalid audio input size".into()); }
    let mut bytes = vec![0; size as usize]; reader.read_exact(&mut bytes).map_err(|e| e.to_string())?; Ok(bytes)
}
#[cfg(any(windows, test))]
fn receive(reader: &mut impl Read) -> Result<(Metadata, Vec<u8>), String> {
    let metadata: Metadata = serde_json::from_slice(&block(reader, 1024)?).map_err(|e| e.to_string())?;
    if !["audio/ogg", "audio/mpeg", "audio/wav", "audio/mp4", "audio/webm", "audio/flac"].contains(&metadata.mime.as_str())
        || metadata.waveform.as_ref().is_some_and(|s| s.len() > 344 || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b)))
        || metadata.theme.as_ref().is_some_and(|theme|theme.len()>10||theme.iter().any(|(key,value)|!["surface","row","text","muted","subtle","accent","ink","ground","hover","rule"].contains(&key.as_str())||![7,9].contains(&value.len())||!value.starts_with('#')||!value[1..].bytes().all(|b|b.is_ascii_hexdigit()))) { return Err("Unsupported audio metadata".into()); }
    Ok((metadata, block(reader, LIMIT)?))
}
#[cfg(any(windows, test))]
fn range(value: &str, len: usize) -> Option<(usize, usize)> {
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    if len == 0 { return None; }
    if start.is_empty() { let suffix = end.parse::<usize>().ok()?; return (suffix > 0).then(|| (len.saturating_sub(suffix), len - 1)); }
    let start = start.parse::<usize>().ok()?;
    let end = if end.is_empty() { len - 1 } else { end.parse::<usize>().ok()?.min(len - 1) };
    (start <= end && start < len).then_some((start, end))
}
fn main() {
    #[cfg(windows)]
    if let Err(error) = run() { eprintln!("Audio player: {error}"); std::process::exit(1); }
    #[cfg(not(windows))]
    { eprintln!("Audio playback requires Windows WebView2"); std::process::exit(1); }
}
#[cfg(windows)]
fn run() -> Result<(), String> {
    use std::{borrow::Cow, sync::{Arc, atomic::{AtomicBool, Ordering}}};
    use tao::{event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, window::WindowBuilder, platform::run_return::EventLoopExtRunReturn};
    use wry::{WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows, WebContext, PermissionResponse, NewWindowResponse, http::Response};
    let mut input = std::io::stdin(); let (metadata, bytes) = receive(&mut input)?;let inline=metadata.inline;
    let configuration = serde_json::to_string(&metadata).map_err(|e| e.to_string())?.replace('<', "\\u003c");
    let html = include_str!("../audio-player.html").replace("/*CONFIGURATION*/null", &configuration);
    // Supply only local, bounded bytes for optional offline waveform analysis.
    // Base64 is inert text; the player retains connect-src 'none'.
    let html = if metadata.waveform.as_deref().is_none_or(str::is_empty) && bytes.len() <= 10*1024*1024 {
        use base64::prelude::*;
        html.replace("<!--AUDIO_BINS_SOURCE-->", &BASE64_STANDARD.encode(&bytes))
    } else { html };
    let profile = tempfile::Builder::new().prefix("threaddeck-audio-private-").tempdir().map_err(|e| e.to_string())?;
    enum EngineEvent{Command(audio_bridge::Command),Close}
    let mut event_loop = EventLoopBuilder::<EngineEvent>::with_user_event().build(); let proxy = event_loop.create_proxy(); let close = proxy.clone();
    std::thread::spawn(move || {
        let mut input=std::io::BufReader::new(input);
        if inline {while let Ok(Some(command))=audio_bridge::read_command(&mut input,false){if proxy.send_event(EngineEvent::Command(command)).is_err(){return;}}}
        else{let _=input.read(&mut[0]);}
        let _ = proxy.send_event(EngineEvent::Close);
    });
    let window = WindowBuilder::new().with_title("ThreadDeck — audio playback · no microphone access")
        .with_visible(!inline).with_inner_size(tao::dpi::LogicalSize::new(640., 320.)).build(&event_loop).map_err(|e| e.to_string())?;
    let mut context = WebContext::new(Some(profile.path().to_path_buf()));
    let navigation = Arc::new(AtomicBool::new(true)); let announced = AtomicBool::new(false);
    let webview = WebViewBuilder::new_with_web_context(&mut context).with_devtools(false).with_clipboard(false).with_autoplay(inline).with_incognito(true)
        .with_default_context_menus(false).with_browser_extensions_enabled(false).with_general_autofill_enabled(false)
        .with_additional_browser_args("--disable-background-networking --no-pings --disable-features=Prerender2,SpeculationRulesPrefetch")
        .with_navigation_handler(move |url| {
            if url == "http://threaddeck-audio.localhost/close" { let _ = close.send_event(EngineEvent::Close); }
            url == URL && navigation.swap(false, Ordering::SeqCst)
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny).with_download_started_handler(|_, _| false)
        .with_permission_handler(|_| PermissionResponse::Deny)
        .with_on_page_load_handler(move |event, url| {
            if !inline && matches!(event, wry::PageLoadEvent::Finished) && url == URL && !announced.swap(true, Ordering::SeqCst) {
                use std::io::Write; let _ = std::io::stdout().write_all(b"ready\n");
            }
        });
    // Registering even a no-op handler exposes window.ipc to the page.
    // Only the embedded player needs a telemetry channel back to Rune.
    let webview = if inline {
        webview.with_ipc_handler(move |request| {
            if request.uri().to_string()!=URL || request.body().len()>4096{return;}
            if let Ok(snapshot)=serde_json::from_str::<audio_bridge::Snapshot>(request.body()){let _=audio_bridge::write_snapshot(&snapshot);}
        })
    } else { webview };
    let webview = webview
        .with_custom_protocol("threaddeck-audio".into(), move |_, request| {
            let audio = request.method() == "GET" && request.uri().path() == "/audio";
            let page = request.method() == "GET" && request.uri().path() == "/player";
            let requested_range = request.headers().get("range");
            let slice = requested_range.and_then(|header| header.to_str().ok()).and_then(|header| range(header, bytes.len()));
            let invalid_range = audio && requested_range.is_some() && slice.is_none();
            let body = if invalid_range { vec![] } else if audio { slice.map_or_else(|| bytes.clone(), |(a, b)| bytes[a..=b].to_vec()) } else if page { html.as_bytes().to_vec() } else { vec![] };
            let mut response = Response::builder().status(if invalid_range { 416 } else if audio && slice.is_some() { 206 } else if audio || page { 200 } else { 403 });
            if audio {
                response = response.header("Accept-Ranges", "bytes");
                if invalid_range { response = response.header("Content-Range", format!("bytes */{}", bytes.len())); }
                else if let Some((a, b)) = slice { response = response.header("Content-Range", format!("bytes {a}-{b}/{}", bytes.len())); }
            }
            response.header("Content-Length", body.len())
                .header("Content-Type", if audio { metadata.mime.as_str() } else { "text/html; charset=utf-8" })
                .header("Content-Security-Policy", CSP).header("Referrer-Policy", "no-referrer").header("X-Content-Type-Options", "nosniff")
                .header("Cache-Control", "no-store").header("X-DNS-Prefetch-Control", "off")
                .body(Cow::Owned(body)).expect("constant headers")
        }).build(&window).map_err(|e| e.to_string())?;
    threaddeck_html_windows::deny_audio_network(&webview.webview(), &webview.environment())?;
    webview.load_url(URL).map_err(|e| e.to_string())?;
    event_loop.run_return(|event, _, control| {
        *control = ControlFlow::Wait;
        match event{
            Event::UserEvent(EngineEvent::Command(command))=>{
                if let Ok(json)=serde_json::to_string(&command){let _=webview.evaluate_script(&format!("window.nativeAudio({json})"));}
            }
            Event::UserEvent(EngineEvent::Close)|Event::WindowEvent { event: WindowEvent::CloseRequested, .. }=>*control=ControlFlow::Exit,
            _=>{}
        }
    });
    drop(webview); drop(context); drop(window); drop(profile); Ok(())
}
#[cfg(test)] mod tests {
    use super::*;
    fn packet(metadata: &[u8], bytes: &[u8]) -> Vec<u8> { [(metadata.len() as u64).to_le_bytes().as_slice(), metadata, (bytes.len() as u64).to_le_bytes().as_slice(), bytes].concat() }
    #[test] fn bounded_single_ranges_support_actual_media_seeking() {
        for (header, expected) in [("bytes=0-", Some((0, 9))), ("bytes=4-7", Some((4, 7))), ("bytes=8-99", Some((8, 9))), ("bytes=-3", Some((7, 9))), ("bytes=-99", Some((0, 9))), ("bytes=10-", None), ("bytes=9-1", None), ("bytes=-0", None), ("bytes=0-2,4-7", None), ("bytes=9999999999999999999999-", None)] { assert_eq!(range(header, 10), expected, "{header}"); }
    }
    #[test] fn protocol_rejects_html_urls_unknown_fields_and_unbounded_input() {
        let valid = br#"{"mime":"audio/wav","light":false,"waveform":null}"#;
        assert!(receive(&mut packet(valid, b"test").as_slice()).is_ok());
        for bad in [br#"{"mime":"text/html","light":false,"waveform":null}"#.as_slice(), br#"{"mime":"audio/wav","light":false,"waveform":"<script>"}"#, br#"{"mime":"audio/wav","light":false,"url":"https://example.com"}"#] { assert!(receive(&mut packet(bad, b"test").as_slice()).is_err()); }
        assert!(receive(&mut packet(valid, b"").as_slice()).is_err());
        assert!(block(&mut (LIMIT as u64 + 1).to_le_bytes().as_slice(), LIMIT).is_err());
        assert!(block(&mut [3u64.to_le_bytes().as_slice(), b"x"].concat().as_slice(), LIMIT).is_err());
        assert!(CSP.contains("connect-src 'none'")); assert!(!CSP.contains("unsafe-eval"));
    }
    #[test]fn presentation_theme_accepts_only_bounded_color_tokens(){
        let theme=br##"{"mime":"audio/wav","light":false,"waveform":null,"theme":{"accent":"#f77c9dff","row":"#222229"}}"##;
        assert!(receive(&mut packet(theme,b"test").as_slice()).is_ok());
        for theme in [br#"{"mime":"audio/wav","light":false,"waveform":null,"theme":{"accent":"url(https://example.com)"}}"#.as_slice(),br##"{"mime":"audio/wav","light":false,"waveform":null,"theme":{"background-image":"#ffffff"}}"##]{assert!(receive(&mut packet(theme,b"test").as_slice()).is_err());}
    }
}
