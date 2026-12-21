//! Narrow safe WebView2 adapters. Never linked by the primary chat executable.
#[cfg(windows)] pub mod app_preview;
#[cfg(windows)]
pub fn deny_network(webview: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
                     environment: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment) -> Result<(), String> {
    firewall(webview, environment, &["http://threaddeck-preview.localhost/document"])
}

/// Separate trusted audio host: never extends the untrusted HTML allowlist.
#[cfg(windows)]
pub fn deny_audio_network(webview: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
                     environment: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment) -> Result<(), String> {
    firewall(webview, environment, &["http://threaddeck-audio.localhost/player", "http://threaddeck-audio.localhost/audio"])
}

/// Distinct trusted recording document, not an extension of either preview host.
#[cfg(windows)]
pub fn deny_recorder_network(webview: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
                     environment: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment) -> Result<(), String> {
    firewall(webview, environment, &["http://threaddeck-recorder.localhost/recorder"])
}

#[cfg(windows)]
fn firewall(webview: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
            environment: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment,
             allowed_urls: &'static [&'static str]) -> Result<(), String> {
    resource_filter(webview,environment,move|target|allowed_urls.contains(&target))
}

/// Untrusted HTML never gets web messages or native host objects, in either mode.
#[cfg(windows)]
pub fn html_resources(webview:&webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    environment:&webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment,
    allowed:impl Fn(&str)->bool+'static)->Result<(),String>{
    // Owned WebView2 settings supplied by Wry on the same STA.
    unsafe{let settings=webview.Settings().map_err(|e|e.to_string())?;
        settings.SetIsWebMessageEnabled(false).map_err(|e|e.to_string())?;
        settings.SetAreHostObjectsAllowed(false).map_err(|e|e.to_string())?;
    }
    resource_filter(webview,environment,allowed)
}
/// Trusted browser-controller events only; attachment JS gets no IPC bridge.
#[cfg(windows)]
#[derive(Clone,Copy)]pub enum HtmlKey{Escape,Next,Previous}
#[cfg(windows)]
pub fn embedded_html_keys(controller:&webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,send:impl Fn(HtmlKey)+'static)->Result<(),String>{
    use webview2_com::{AcceleratorKeyPressedEventHandler,MoveFocusRequestedEventHandler,Microsoft::Web::WebView2::Win32::*};
    let send=std::rc::Rc::new(send);let escape=send.clone();
    // Interfaces are owned by Wry on this STA. Handlers retain only a typed
    // callback into the helper's stdout, never a page-supplied message handler.
    unsafe{
        let mut token=0;
        controller.add_AcceleratorKeyPressed(&AcceleratorKeyPressedEventHandler::create(Box::new(move|_,args|{
            if let Some(args)=args{let mut key=0;let mut kind=COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;args.VirtualKey(&mut key)?;args.KeyEventKind(&mut kind)?;
                if key==27&&kind==COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN{args.SetHandled(true)?;escape(HtmlKey::Escape);}}
            Ok(())
        })),&mut token).map_err(|e|e.to_string())?;
        controller.add_MoveFocusRequested(&MoveFocusRequestedEventHandler::create(Box::new(move|_,args|{
            if let Some(args)=args{let mut reason=COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;args.Reason(&mut reason)?;
                if reason==COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT{args.SetHandled(true)?;send(HtmlKey::Next);}
                else if reason==COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS{args.SetHandled(true)?;send(HtmlKey::Previous);}}
            Ok(())
        })),&mut token).map_err(|e|e.to_string())?;
    }Ok(())
}
#[cfg(windows)]
pub fn focus_html(controller:&webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,previous:bool)->Result<(),String>{
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    // Same owned STA controller; focus changes confer no page capability.
    unsafe{controller.MoveFocus(if previous{COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS}else{COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT}).map_err(|e|e.to_string())}
}
#[cfg(windows)]
fn resource_filter(webview:&webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    environment:&webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment,
    allowed_url:impl Fn(&str)->bool+'static)->Result<(),String>{
    use webview2_com::{WebResourceRequestedEventHandler, take_pwstr, Microsoft::Web::WebView2::Win32::*};
    use windows::{core::{PWSTR, w}, Win32::System::Com::IStream};
    // Both COM interfaces are valid, owned handles supplied by Wry on this STA.
    // Rejected requests receive an empty response without network I/O. Static
    // media hosts retain exact URL allowlists; consent-scoped HTML supplies its
    // own policy. The initial custom-protocol document never needs network I/O.
    unsafe {
        webview.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL).map_err(|e| e.to_string())?;
        let blocked = environment.CreateWebResourceResponse(None::<&IStream>, 403, w!("Blocked"), w!("Content-Type: text/plain\r\nCache-Control: no-store")).map_err(|e| e.to_string())?;
        let mut token = 0;
        webview.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()); };
            let allowed = (|| -> windows::core::Result<bool> {
                let request = args.Request()?;
                let mut uri = PWSTR::null(); request.Uri(&mut uri)?;
                Ok(allowed_url(&take_pwstr(uri)))
            })().unwrap_or(false);
            if !allowed { args.SetResponse(&blocked)?; }
            Ok(())
        })), &mut token).map_err(|e| e.to_string())?;
    }
    Ok(())
}
