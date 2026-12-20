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
