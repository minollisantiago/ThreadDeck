//! Standalone unprivileged WebView2 host. No app/backend/state modules are linked.
#![forbid(unsafe_code)]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(any(windows, test))]
use std::io::Read;
#[cfg(any(windows,test))]
#[path="../html_policy.rs"]mod policy;

pub const LIMIT: usize = 10 * 1024 * 1024;
#[cfg(windows)]
pub const URL: &str = policy::DOCUMENT;
#[cfg(any(windows, test))]
pub const CSP: &str = policy::Mode::Safe.csp();

#[cfg(any(windows,test))]
fn options(args:impl IntoIterator<Item=String>)->Result<(policy::Mode,String,u16,Option<(isize,u32)>),String>{
    let(mut mode,mut title,mut port)=(policy::Mode::Safe,"HTML attachment".to_owned(),43127);
    let mut seen=std::collections::HashSet::new();let mut args=args.into_iter();
    let(mut parent,mut parent_pid)=(None,None);
    while let Some(arg)=args.next(){
        if !seen.insert(arg.clone()){return Err("Duplicate HTML preview option".into());}
        match arg.as_str(){
            "--isolated-html-preview"=>{},
            "--mode"=>mode=match args.next().as_deref(){Some("safe")=>policy::Mode::Safe,Some("interactive")=>policy::Mode::Interactive,Some("mp4")=>policy::Mode::Mp4,Some("webm")=>policy::Mode::Webm,_=>return Err("Invalid preview mode".into())},
            "--title"=>title=args.next().ok_or("Missing HTML preview title")?.chars().filter(|c|!c.is_control()).take(180).collect(),
            "--dashboard-port"=>port=args.next().ok_or("Missing dashboard port")?.parse::<u16>().ok().filter(|p|*p>0).ok_or("Invalid dashboard port")?,
            "--embed-parent"=>parent=Some(args.next().ok_or("Missing parent handle")?.parse::<isize>().ok().filter(|p|*p>0).ok_or("Invalid parent handle")?),
            "--parent-pid"=>parent_pid=Some(args.next().ok_or("Missing parent process")?.parse::<u32>().ok().filter(|p|*p>0).ok_or("Invalid parent process")?),
            _=>return Err("Unknown HTML preview option".into()),
        }
    }let embedding=match(parent,parent_pid){(None,None)=>None,(Some(hwnd),Some(pid))=>Some((hwnd,pid)),_=>return Err("HTML embedding requires both parent handle and process".into())};
    if mode.video_mime().is_some() && embedding.is_none(){return Err("Video requires an embedded player".into());}
    Ok((mode,title,port,embedding))
}

#[cfg(any(windows, test))]
fn receive_bytes(reader: &mut impl Read) -> Result<Vec<u8>, String> {
    let mut size = [0; 8]; reader.read_exact(&mut size).map_err(|e| e.to_string())?;
    let size = u64::from_le_bytes(size);
    if size > LIMIT as u64 { return Err("Embedded previews are limited to 10 MiB".into()); }
    let mut bytes = vec![0; size as usize]; reader.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

#[cfg(any(windows, test))]
fn receive(reader: &mut impl Read) -> Result<String, String> {
    let bytes = receive_bytes(reader)?;
    String::from_utf8(bytes).map_err(|_| "HTML preview requires UTF-8; source/download remains available".into())
}

fn main() {
    #[cfg(windows)]
    if let Err(error) = windows_helper() { eprintln!("Isolated HTML preview: {error}"); std::process::exit(1); }
    #[cfg(not(windows))]
    { eprintln!("Isolated rendering requires Windows WebView2"); std::process::exit(1); }
}

#[cfg(windows)]
fn windows_helper() -> Result<(), String> {
    use std::{borrow::Cow, io::BufRead,sync::{Arc, atomic::{AtomicBool, Ordering}}};
    use tao::{event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, window::WindowBuilder};
    use tao::platform::run_return::EventLoopExtRunReturn;
    use tao::platform::windows::WindowBuilderExtWindows;
    use wry::{WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows, WebContext, PermissionResponse, NewWindowResponse, http::Response};
    let mut input = std::io::stdin();
    let(mode,title,dashboard_port,embedding)=options(std::env::args().skip(1))?;
    let bounds=embedding.map(|(parent,pid)|threaddeck_native_windows::html_parent_bounds(parent,pid)).transpose()?;
    // Only the companion builds the player. Neither filenames nor raw attachment
    // bytes are ever interpreted as markup, script, or a remote media address.
    let html = if let Some(mime) = mode.video_mime() {
        use base64::prelude::*;
        let bytes = receive_bytes(&mut input)?;
        let accent = std::env::var("THREADDECK_VIDEO_ACCENT").ok()
            .filter(|s| s.len()==7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()))
            .unwrap_or_else(|| "#f77c9d".into());
        include_str!("../video-player.html").replace("VIDEO_ACCENT", &accent).replace("VIDEO_MIME", mime).replace("VIDEO_DATA", &BASE64_STANDARD.encode(bytes))
    } else { receive(&mut input)? };
    let profile = tempfile::Builder::new().prefix("threaddeck-html-isolated-").tempdir().map_err(|e| e.to_string())?;
    enum HostEvent{Close,Focus(bool),Ready}
    let mut event_loop = EventLoopBuilder::<HostEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    std::thread::spawn(move || {let mut input=std::io::BufReader::new(input);loop{
        let mut line=vec![];let result=input.by_ref().take(65).read_until(b'\n',&mut line);
        let event=match(result,line.as_slice()){
            (Ok(_),b"focus-next\n")=>HostEvent::Focus(false),(Ok(_),b"focus-previous\n")=>HostEvent::Focus(true),_=>HostEvent::Close,
        };let closing=matches!(event,HostEvent::Close);if proxy.send_event(event).is_err()||closing{break;}
    }});
    let description=match mode{policy::Mode::Safe=>"safe static HTML",policy::Mode::Interactive=>"UNSAFE interactive HTML · scripts and network enabled",_=>"Video"};
    let mut window=WindowBuilder::new().with_title(format!("{title} · {description} · ThreadDeck Rust"));
    if let(Some((parent,_)),Some((w,h)))=(embedding,bounds){window=window.with_parent_window(parent).with_decorations(false).with_resizable(false).with_visible(false).with_position(tao::dpi::PhysicalPosition::new(0,0)).with_inner_size(tao::dpi::PhysicalSize::new(w,h));}
    else{window=window.with_inner_size(tao::dpi::LogicalSize::new(1000.,760.));}
    let window=window.build(&event_loop).map_err(|e|e.to_string())?;
    let mut context = WebContext::new(Some(profile.path().to_path_buf()));
    let first = Arc::new(AtomicBool::new(true));
    let navigation = first.clone();
    let announced = Arc::new(AtomicBool::new(false));let loaded=announced.clone();let ready=event_loop.create_proxy();
    let builder=WebViewBuilder::new_with_web_context(&mut context);
    let builder=if mode==policy::Mode::Safe{builder.with_javascript_disabled()}else{builder};
    let webview = builder.with_devtools(false).with_clipboard(false).with_autoplay(mode.video_mime().is_some()).with_incognito(true)
        .with_default_context_menus(false).with_browser_extensions_enabled(false)
        .with_additional_browser_args("--disable-background-networking --no-pings --disable-features=Prerender2,SpeculationRulesPrefetch")
        .with_general_autofill_enabled(false)
        .with_navigation_handler(move |url| url==URL&&navigation.swap(false,Ordering::SeqCst)||mode==policy::Mode::Interactive&&url.starts_with(&format!("{URL}#")))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_permission_handler(|_| PermissionResponse::Deny)
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, wry::PageLoadEvent::Finished) && url == URL && !loaded.swap(true, Ordering::SeqCst) {
                use std::io::Write;
                let _ = std::io::stdout().write_all(if embedding.is_some(){mode.embedded_acknowledgement()}else{mode.acknowledgement()});
                let _=ready.send_event(HostEvent::Ready);
            }
        })
        .with_custom_protocol("threaddeck-preview".into(), move |_, request| {
            let allowed = request.method() == "GET" && request.uri().path() == "/document";
            Response::builder().status(if allowed { 200 } else { 403 })
                .header("Content-Type", "text/html; charset=utf-8").header("Content-Security-Policy", mode.csp())
                .header("Referrer-Policy", "no-referrer").header("X-Content-Type-Options", "nosniff")
                .header("Cache-Control", "no-store")
                .header("X-DNS-Prefetch-Control", "off")
                .body(Cow::Owned(if allowed { html.as_bytes().to_vec() } else { vec![] })).expect("constant response headers")
        })
        .build(&window).map_err(|e| e.to_string())?;
    threaddeck_html_windows::html_resources(&webview.webview(),&webview.environment(),move|target|policy::resource_allowed(mode,dashboard_port,target))?;
    if embedding.is_some(){threaddeck_html_windows::embedded_html_keys(&webview.controller(),move|key|{
        if announced.load(Ordering::SeqCst){use std::io::Write;let _=std::io::stdout().write_all(match key{threaddeck_html_windows::HtmlKey::Escape=>b"escape\n",threaddeck_html_windows::HtmlKey::Next=>b"tab-next\n",threaddeck_html_windows::HtmlKey::Previous=>b"tab-previous\n"});}
    })?;}
    webview.load_url(URL).map_err(|e| e.to_string())?;
    event_loop.run_return(|event, _, control| {
        *control = ControlFlow::Wait;
        match event{
            Event::UserEvent(HostEvent::Close)|Event::WindowEvent{event:WindowEvent::CloseRequested|WindowEvent::Destroyed,..}=>*control=ControlFlow::Exit,
            Event::UserEvent(HostEvent::Ready)=>{if embedding.is_some(){window.set_visible(true);}},
            Event::UserEvent(HostEvent::Focus(previous))=>{if embedding.is_some(){let _=threaddeck_html_windows::focus_html(&webview.controller(),previous);}},
            Event::WindowEvent{event:WindowEvent::Resized(_)|WindowEvent::ScaleFactorChanged{..},..}=>{
                let size=window.inner_size().to_logical::<f64>(window.scale_factor());
                let _=webview.set_bounds(wry::Rect{position:wry::dpi::LogicalPosition::new(0.0,0.0).into(),size:wry::dpi::LogicalSize::new(size.width.max(1.0),size.height.max(1.0)).into()});
            },_=>{}
        }
    });
    drop(webview); drop(context); drop(window); drop(profile);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn binary_video_cannot_request_interactive_html_or_external_resources() {
        assert_eq!(receive_bytes(&mut [2u64.to_le_bytes().as_slice(), &[0,255]].concat().as_slice()).unwrap(),vec![0,255]);
        for mode in [policy::Mode::Mp4,policy::Mode::Webm] {
            assert!(options(["--mode",mode.argument()].map(String::from)).is_err());
            let args=["--embed-parent","123","--parent-pid","456","--mode",mode.argument()];
            assert_eq!(options(args.map(String::from)).unwrap().0,mode);
            assert!(policy::resource_allowed(mode,43127,&format!("data:{};base64,AAAA",mode.video_mime().unwrap())));
            for url in ["https://example.org/clip.mp4","http://localhost:43127/","data:text/html,hello","file:///C:/clip.mp4"] {
                assert!(!policy::resource_allowed(mode,43127,url));
            }
        }
    }
    #[test] fn bounded_pipe_rejects_oversize_truncation_and_invalid_utf8() {
        assert!(receive(&mut ((LIMIT as u64 + 1).to_le_bytes().as_slice())).is_err());
        assert!(receive(&mut [1u64.to_le_bytes().as_slice(), &[]].concat().as_slice()).is_err());
        assert!(receive(&mut [1u64.to_le_bytes().as_slice(), &[255]].concat().as_slice()).is_err());
        let raw = "<script>untrusted()</script><h1>Café</h1>";
        assert_eq!(receive(&mut [(raw.len() as u64).to_le_bytes().as_slice(), raw.as_bytes()].concat().as_slice()).unwrap(), raw);
    }
    #[test] fn non_relaxable_header_contract() {
        for directive in ["sandbox;", "default-src 'none'", "script-src 'none'", "connect-src 'none'", "frame-src 'none'", "form-action 'none'", "base-uri 'none'"] { assert!(CSP.contains(directive)); }
        assert!(!CSP.contains("allow-scripts")); assert!(!CSP.contains("allow-same-origin"));
    }
    #[test]fn mode_must_be_an_explicit_separate_option_and_never_comes_from_a_filename(){
        let args=|values:&[&str]|values.iter().map(|v|v.to_string()).collect::<Vec<_>>();
        assert_eq!(options(args(&[])).unwrap().0,policy::Mode::Safe);
        assert_eq!(options(args(&["--title","--mode interactive"])).unwrap().0,policy::Mode::Safe);
        assert_eq!(options(args(&["--mode","interactive","--dashboard-port","44444"])).unwrap().0,policy::Mode::Interactive);
        for values in[vec!["--mode"],vec!["--mode","unsafe"],vec!["--mode","interactive","--mode","safe"],vec!["--title"],vec!["--dashboard-port","0"]]{assert!(options(args(&values)).is_err());}
        for values in[vec!["--embed-parent","1"],vec!["--parent-pid","1"],vec!["--embed-parent","0","--parent-pid","1"]]{assert!(options(args(&values)).is_err());}
        assert_eq!(options(args(&["--embed-parent","123","--parent-pid","456"])).unwrap().3,Some((123,456)));
    }
}
