//! Local-app preview adapter; intentionally separate from static HTML/media firewalls.
use webview2_com::{Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, WebResourceRequestedEventHandler, take_pwstr};
use windows::{core::{PWSTR,w},Win32::System::Com::IStream};

#[derive(Clone, Copy)]
pub enum Shortcut { Address, Next, Previous, DevTools }

pub fn shortcuts(controller: &ICoreWebView2Controller, notify: impl Fn(Shortcut) + 'static) -> Result<(), String> {
    use webview2_com::{AcceleratorKeyPressedEventHandler, MoveFocusRequestedEventHandler};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
    let notify = std::rc::Rc::new(notify);
    let tab = notify.clone();
    // Both subscriptions belong to this controller. Queue actions for Rune's
    // next poll, outside WebView2's synchronous keyboard callback.
    unsafe {
        let mut token = 0;
        controller.add_MoveFocusRequested(&MoveFocusRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut reason = COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;
            args.Reason(&mut reason)?;
            let action = match reason {
                COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT => Shortcut::Next,
                COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS => Shortcut::Previous,
                _ => return Ok(()),
            };
            args.SetHandled(true)?;
            tab(action);
            Ok(())
        })), &mut token).map_err(|e|e.to_string())?;
        controller.add_AcceleratorKeyPressed(&AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
            args.KeyEventKind(&mut kind)?;
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || GetKeyState(VK_MENU.0.into()) < 0 { return Ok(()) }
            let mut key = 0;
            args.VirtualKey(&mut key)?;
            let ctrl = GetKeyState(VK_CONTROL.0.into()) < 0;
            let shift = GetKeyState(VK_SHIFT.0.into()) < 0;
            let action = match (key, ctrl, shift) {
                (0x4c, true, false) | (0x75, false, false) => Shortcut::Address, // Ctrl+L or F6
                (0x49, true, true) | (0x7b, false, false) => Shortcut::DevTools,
                _ => return Ok(()),
            };
            let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
            args.PhysicalKeyStatus(&mut status)?;
            args.SetHandled(true)?;
            if !status.WasKeyDown.as_bool() { notify(action); }
            Ok(())
        })), &mut token).map_err(|e|e.to_string())?;
    }
    Ok(())
}

pub fn focus_toolbar(controller: &ICoreWebView2Controller) -> Result<(), String> {
    use windows::Win32::UI::{Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::{GetAncestor, GA_ROOT}};
    // Wry's immediate parent is a NativeView host, not the keyboard owner.
    // Resolve the top-level window from this controller on the owning STA.
    unsafe {
        let mut host = Default::default();
        controller.ParentWindow(&mut host).map_err(|e|e.to_string())?;
        let root = GetAncestor(host, GA_ROOT);
        if root.is_invalid() { return Err("Preview window is no longer available.".into()); }
        SetFocus(Some(root)).map_err(|e|e.to_string())?;
    }
    Ok(())
}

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
