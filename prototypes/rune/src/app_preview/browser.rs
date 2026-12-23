//! The app content has no IPC/preload/host-object bridge. Only native UI owns controls.
use super::{Event,model};
use std::sync::{Arc,mpsc};
use wry::WebViewExtWindows;

pub struct Browser { view:wry::WebView, _context:wry::WebContext, bounds:(f32,f32) }
impl Browser {
    pub fn new(slot:&rune::NativeView,profile:&std::path::Path,url:&url::Url,port:u16,generation:u64,events:mpsc::Sender<Event>,wake:Arc<dyn Fn()+Send+Sync>,bounds:(f32,f32))->Result<Self,String>{
        use wry::{WebViewBuilder,WebViewBuilderExtWindows,WebContext,NewWindowResponse,PermissionResponse};
        let mut context=WebContext::new(Some(profile.to_path_buf()));let selected=url.clone();let blocked=events.clone();let nav_wake=wake.clone();let titles=events.clone();let title_wake=wake.clone();
        // The entire profile is an owned temporary directory for this window.
        // Keep normal profile storage across Connect/Reload, then remove it on close.
        let view=WebViewBuilder::new_with_web_context(&mut context).with_visible(false).with_incognito(false).with_devtools(true).with_clipboard(false).with_autoplay(false)
            .with_default_context_menus(false).with_browser_extensions_enabled(false).with_general_autofill_enabled(false)
            .with_additional_browser_args("--disable-background-networking --no-pings --disable-features=Prerender2,SpeculationRulesPrefetch")
            .with_navigation_handler(move|target|{let allowed=model::navigation_allowed(&selected,&target);if !allowed&&target!="about:blank"{let _=blocked.send(Event::Blocked(generation));nav_wake();}allowed})
            .with_new_window_req_handler(|_,_|NewWindowResponse::Deny).with_download_started_handler(|_,_|false).with_permission_handler(|_|PermissionResponse::Deny)
            .with_document_title_changed_handler(move|title|{let _=titles.send(Event::Title(generation,title.chars().take(160).collect()));title_wake();})
            .build_as_child(slot).map_err(|e|e.to_string())?;
        let keys=events.clone();let key_wake=wake.clone();
        threaddeck_html_windows::app_preview::shortcuts(&view.controller(),move|key|{let _=keys.send(Event::Key(generation,key));key_wake();})?;
        threaddeck_html_windows::app_preview::configure(&view.webview(),&view.environment(),move|url|model::resource_allowed(url,port),move|success,url,error|{let _=events.send(Event::Complete(generation,success,url,error));wake();})?;
        let mut browser=Self{view,_context:context,bounds:(0.0,0.0)};browser.resize(bounds)?;browser.view.load_url(url.as_str()).map_err(|e|e.to_string())?;Ok(browser)
    }
    pub fn resize(&mut self,bounds:(f32,f32))->Result<(),String>{if self.bounds!=bounds{self.view.set_bounds(wry::Rect{position:wry::dpi::LogicalPosition::new(0.0,0.0).into(),size:wry::dpi::LogicalSize::new(bounds.0.max(1.0)as f64,bounds.1.max(1.0)as f64).into()}).map_err(|e|e.to_string())?;self.bounds=bounds;}Ok(())}
    pub fn visible(&self,visible:bool){let _=self.view.set_visible(visible);}
    pub fn navigate(&self,url:&url::Url)->Result<(),String>{self.view.load_url(url.as_str()).map_err(|e|e.to_string())}
    pub fn devtools(&self){self.view.open_devtools();}
    pub fn focus_toolbar(&self)->Result<(),String>{threaddeck_html_windows::app_preview::focus_toolbar(&self.view.controller())}
    pub fn focus_page(&self,previous:bool)->Result<(),String>{threaddeck_html_windows::focus_html(&self.view.controller(),previous)}
}
