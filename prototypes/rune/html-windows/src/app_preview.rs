//! Local-app preview adapter; intentionally separate from static HTML/media firewalls.
use webview2_com::{Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, WebResourceRequestedEventHandler, take_pwstr};
use windows::{core::{PWSTR,w},Win32::System::Com::IStream};

pub fn configure(
    webview:&ICoreWebView2, environment:&ICoreWebView2Environment,
    allowed:impl Fn(&str)->bool+'static, completed:impl Fn(bool,String,String)+'static,
)->Result<(),String>{
    // Valid owned COM handles supplied by Wry on this window's STA. No host
    // objects, web messages or application capability are made available to pages.
    unsafe{
        let settings=webview.Settings().map_err(|e|e.to_string())?;
        settings.SetIsWebMessageEnabled(false).map_err(|e|e.to_string())?;
        settings.SetAreHostObjectsAllowed(false).map_err(|e|e.to_string())?;
        settings.SetIsBuiltInErrorPageEnabled(false).map_err(|e|e.to_string())?;
        webview.AddWebResourceRequestedFilter(w!("*"),COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL).map_err(|e|e.to_string())?;
        let blocked=environment.CreateWebResourceResponse(None::<&IStream>,403,w!("Blocked"),w!("Content-Type: text/plain\r\nCache-Control: no-store")).map_err(|e|e.to_string())?;
        let mut token=0;
        webview.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move|_,args|{
            let Some(args)=args else{return Ok(());};
            let permitted=(||->windows::core::Result<bool>{let request=args.Request()?;let mut uri=PWSTR::null();request.Uri(&mut uri)?;Ok(allowed(&take_pwstr(uri)))})().unwrap_or(false);
            if !permitted{args.SetResponse(&blocked)?;}Ok(())
        })),&mut token).map_err(|e|e.to_string())?;
        webview.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move|sender,args|{
            let(Some(sender),Some(args))=(sender,args)else{return Ok(());};
            let mut success=Default::default();args.IsSuccess(&mut success)?;let mut error=COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;args.WebErrorStatus(&mut error)?;
            let mut uri=PWSTR::null();sender.Source(&mut uri)?;
            let uri=take_pwstr(uri);
            if uri!="about:blank"&&error!=COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED{completed(success.as_bool(),uri,format!("{error:?}"));}Ok(())
        })),&mut token).map_err(|e|e.to_string())?;
    }Ok(())
}
