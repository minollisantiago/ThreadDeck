//! Standalone unprivileged WebView2 host. No app/backend/state modules are linked.
#![forbid(unsafe_code)]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(any(windows, test))]
use std::io::Read;

pub const LIMIT: usize = 10 * 1024 * 1024;
#[cfg(windows)]
pub const URL: &str = "http://threaddeck-preview.localhost/document";
#[cfg(any(windows, test))]
pub const CSP: &str = "sandbox; default-src 'none'; script-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";

#[cfg(any(windows, test))]
fn receive(reader: &mut impl Read) -> Result<String, String> {
    let mut size = [0; 8]; reader.read_exact(&mut size).map_err(|e| e.to_string())?;
    let size = u64::from_le_bytes(size);
    if size > LIMIT as u64 { return Err("HTML previews are limited to 10 MiB".into()); }
    let mut bytes = vec![0; size as usize]; reader.read_exact(&mut bytes).map_err(|e| e.to_string())?;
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
    use std::{borrow::Cow, sync::{Arc, atomic::{AtomicBool, Ordering}}};
    use tao::{event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, window::WindowBuilder};
    use tao::platform::run_return::EventLoopExtRunReturn;
    use wry::{WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows, WebContext, PermissionResponse, NewWindowResponse, http::Response};
    let mut input = std::io::stdin();
    let html = receive(&mut input)?;
    let profile = tempfile::Builder::new().prefix("threaddeck-html-isolated-").tempdir().map_err(|e| e.to_string())?;
    let mut event_loop = EventLoopBuilder::<()>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    std::thread::spawn(move || { let mut byte = [0]; let _ = input.read(&mut byte); let _ = proxy.send_event(()); });
    let title=std::env::args().skip(1).collect::<Vec<_>>();let title=if title.first().map(String::as_str)==Some("--title"){title.get(1).map(String::as_str).unwrap_or("HTML attachment")}else{"HTML attachment"};
    let title:String=title.chars().filter(|c|!c.is_control()).take(180).collect();
    let window = WindowBuilder::new().with_title(format!("{title} · isolated static HTML · ThreadDeck Rust"))
        .with_inner_size(tao::dpi::LogicalSize::new(1000., 760.)).build(&event_loop).map_err(|e| e.to_string())?;
    let mut context = WebContext::new(Some(profile.path().to_path_buf()));
    let first = Arc::new(AtomicBool::new(true));
    let navigation = first.clone();
    let announced = AtomicBool::new(false);
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_javascript_disabled().with_devtools(false).with_clipboard(false).with_autoplay(false).with_incognito(true)
        .with_default_context_menus(false).with_browser_extensions_enabled(false)
        .with_additional_browser_args("--disable-background-networking --no-pings --disable-features=Prerender2,SpeculationRulesPrefetch")
        .with_general_autofill_enabled(false)
        .with_navigation_handler(move |url| url == URL && navigation.swap(false, Ordering::SeqCst))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_permission_handler(|_| PermissionResponse::Deny)
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, wry::PageLoadEvent::Finished) && url == URL && !announced.swap(true, Ordering::SeqCst) {
                use std::io::Write;
                let _ = std::io::stdout().write_all(b"ready\n");
            }
        })
        .with_custom_protocol("threaddeck-preview".into(), move |_, request| {
            let allowed = request.method() == "GET" && request.uri().path() == "/document";
            Response::builder().status(if allowed { 200 } else { 403 })
                .header("Content-Type", "text/html; charset=utf-8").header("Content-Security-Policy", CSP)
                .header("Referrer-Policy", "no-referrer").header("X-Content-Type-Options", "nosniff")
                .header("Cache-Control", "no-store")
                .header("X-DNS-Prefetch-Control", "off")
                .body(Cow::Owned(if allowed { html.as_bytes().to_vec() } else { vec![] })).expect("constant response headers")
        })
        .build(&window).map_err(|e| e.to_string())?;
    threaddeck_html_windows::deny_network(&webview.webview(), &webview.environment())?;
    webview.load_url(URL).map_err(|e| e.to_string())?;
    event_loop.run_return(|event, _, control| {
        *control = ControlFlow::Wait;
        if matches!(event, Event::UserEvent(()) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. }) { *control = ControlFlow::Exit; }
    });
    drop(webview); drop(context); drop(window); drop(profile);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
