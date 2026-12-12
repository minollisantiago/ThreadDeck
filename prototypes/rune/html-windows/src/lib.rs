//! Narrow safe adapter for a WebView2 request firewall. Never linked by Rune UI.
#[cfg(windows)]
pub fn deny_network(webview: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
                    environment: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment) -> Result<(), String> {
    use webview2_com::{WebResourceRequestedEventHandler, take_pwstr, Microsoft::Web::WebView2::Win32::*};
    use windows::{core::{PWSTR, w}, Win32::System::Com::IStream};
    // Both COM interfaces are valid, owned handles supplied by Wry on this STA.
    // Each request receives an empty response unless it is our one local document;
    // the custom-protocol handler supplies that document without network I/O.
    unsafe {
        webview.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL).map_err(|e| e.to_string())?;
        let blocked = environment.CreateWebResourceResponse(None::<&IStream>, 403, w!("Blocked"), w!("Content-Type: text/plain\r\nCache-Control: no-store")).map_err(|e| e.to_string())?;
        let mut token = 0;
        webview.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()); };
            let allowed = (|| -> windows::core::Result<bool> {
                let request = args.Request()?;
                let mut uri = PWSTR::null(); request.Uri(&mut uri)?;
                Ok(take_pwstr(uri) == "http://threaddeck-preview.localhost/document")
            })().unwrap_or(false);
            if !allowed { args.SetResponse(&blocked)?; }
            Ok(())
        })), &mut token).map_err(|e| e.to_string())?;
    }
    Ok(())
}
