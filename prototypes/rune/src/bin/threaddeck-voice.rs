//! Disposable call-only WebView2 helper, separate from recorder and previews.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use std::{io::{BufRead, Write},sync::atomic::{AtomicBool, Ordering}};
    use tao::{event::Event, event_loop::{ControlFlow, EventLoopBuilder},window::WindowBuilder};
    use wry::{WebViewBuilder, WebViewBuilderExtWindows, WebContext, PermissionKind, PermissionResponse, NewWindowResponse};
    let mut lines = std::io::stdin().lock().lines();
    let Some(Ok(config)) = lines.next() else {return};
    drop(lines);
    let Ok(ticket) = serde_json::from_str::<serde_json::Value>(&config) else {return};
    let Some(port) = ticket["port"].as_u64().filter(|v| (1024..=65535).contains(v)) else {return};
    let Some(token) = ticket["token"].as_str().filter(|v|v.len()==64 && v.bytes().all(|b|b.is_ascii_hexdigit())) else {return};
    let url = format!("http://127.0.0.1:{port}/native#{token}");
    let events = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = events.create_proxy();
    std::thread::spawn(move || {
        for cmd in std::io::stdin().lock().lines().map_while(Result::ok) {
            let selection=cmd.strip_prefix("select:").is_some_and(|id|id.len()<=20 && id.bytes().all(|b|b.is_ascii_digit()));
            if !(selection || matches!(cmd.as_str(),"mute"|"resume")) || proxy.send_event(cmd).is_err(){break;}
        }
        let _ = proxy.send_event("end".into());
    });
    let window = WindowBuilder::new().with_visible(false).build(&events).unwrap();
    let profile = tempfile::tempdir().unwrap();
    let mut context = WebContext::new(Some(profile.path().to_owned()));
    let first = AtomicBool::new(true);
    let mic = AtomicBool::new(true);
    let target = url.clone();
    let web = WebViewBuilder::new_with_web_context(&mut context).with_devtools(false).with_clipboard(false)
        .with_incognito(true).with_autoplay(true).with_default_context_menus(false).with_browser_extensions_enabled(false)
        .with_navigation_handler(move |next| next == target && first.swap(false,Ordering::SeqCst))
        .with_new_window_req_handler(|_,_|NewWindowResponse::Deny).with_download_started_handler(|_,_|false)
        .with_permission_handler(move |kind| if matches!(kind,PermissionKind::Microphone) && mic.swap(false,Ordering::SeqCst) {PermissionResponse::Allow} else {PermissionResponse::Deny})
        .with_ipc_handler(move |request| {
            if request.uri().port_u16()!=Some(port as u16) || request.body().len()>2048 {return;}
            let mut out=std::io::stdout().lock();
            let _=writeln!(out,"{}",request.body()).and_then(|_|out.flush());
        }).with_url(&url).build(&window).unwrap();
    events.run(move |event,_,control| {
        *control=ControlFlow::Wait;
        if let Event::UserEvent(cmd)=event {
            match cmd.as_str(){
                "mute"=>{let _=web.evaluate_script("window.muteVoice(true)");},
                "resume"=>{let _=web.evaluate_script("window.muteVoice(false)");},
                value if value.starts_with("select:")=>{let _=web.evaluate_script(&format!("window.selectVoice('{}')",&value[7..]));},
                _=>*control=ControlFlow::Exit,
            }
        }
    });
}
