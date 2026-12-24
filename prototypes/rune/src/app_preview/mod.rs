mod model;
mod ui;
#[cfg(windows)]mod browser;
use crate::appearance::Preferences;
use rune::{NativeView,TextEdit,Tx};
use std::{sync::{Arc,mpsc},time::{Duration,Instant}};
pub enum Event { Complete(u64,bool,String,String), Title(u64,String), Blocked(u64),
    #[cfg(windows)] Key(u64, threaddeck_html_windows::app_preview::Shortcut),
}

// Load only this window's artwork. Rune advances APNGs while they are drawn;
// the still is the same opening frame for the reduced-motion preference.
struct Hush {
    brand: rune::Image,
    animated: rune::Image,
    still: rune::Image,
}
impl Hush {
    fn load(scene: model::Scene, cache: &rune::ImageCache) -> Self {
        macro_rules! artwork {
            ($name:literal) => { Self {
                brand: cache.load(include_bytes!("../../../../electron/brand.png") as &[u8]),
                animated: cache.load(include_bytes!(concat!("../../../../electron/hush/", $name, ".apng")) as &[u8]),
                still: cache.load(include_bytes!(concat!("../../../../electron/hush/", $name, ".png")) as &[u8]),
            } };
        }
        match scene {
            model::Scene::Sleep => artwork!("sleep"),
            model::Scene::Watch => artwork!("watch"),
            model::Scene::Lofi => artwork!("lofi"),
            model::Scene::Fishing => artwork!("fishing"),
        }
    }
}
pub struct State {
    scene: model::Scene, hush: Option<Hush>,
    pub preferences:Preferences,pub port:u16,pub input:TextEdit,pub url:Option<url::Url>,pub current_url:String,pub title:String,
    pub status:String,pub connected:bool,pub loading:bool,pub phone:bool,pub history:model::History,
    pub history_open:bool,pub history_query:String,pub selected:Option<usize>,pub history_width:f32,
    pub slot:NativeView,pub bounds:(f32,f32),pub pending:bool,pub generation:u64,pub started:Option<Instant>,
    events:mpsc::Receiver<Event>,send:mpsc::Sender<Event>,commands:Option<mpsc::Receiver<Option<model::Command>>>,
    wake:Option<Arc<dyn Fn()+Send+Sync>>,pub window:Option<rune::WindowHandle>,
    #[cfg(windows)]browser:Option<browser::Browser>,
    #[cfg(windows)]profile:Option<tempfile::TempDir>,
}
const EMPTY:&str="Enter the port of an already running app. Its dev server supplies hot reload.";
impl State {
    fn new(configuration:model::Configuration,path:Option<std::path::PathBuf>)->Self{
        let(send,events)=mpsc::channel();
        Self{scene:configuration.scene,hush:None,preferences:configuration.theme.preferences(),port:configuration.dashboard_port,input:TextEdit::new(""),url:None,current_url:String::new(),title:String::new(),status:EMPTY.into(),connected:false,loading:false,phone:false,
            history:model::History::new(path,configuration.dashboard_port),history_open:false,history_query:String::new(),selected:None,history_width:0.0,slot:NativeView::new(),bounds:(0.0,0.0),pending:false,generation:0,started:None,
            events,send,commands:None,wake:None,window:None,#[cfg(windows)]browser:None,#[cfg(windows)]profile:None}
    }
    pub fn matches(&self)->Vec<model::Entry>{self.history.matches(&self.history_query)}
    fn begin(&mut self,value:&str){
        self.history_open=false;self.selected=None;
        match model::preview_url(value,self.port){
            Ok(url)=>{
                self.generation+=1;self.url=Some(url.clone());self.input.replace_text(url.as_str());self.current_url.clear();self.title.clear();self.connected=false;self.loading=true;self.status="Connecting…".into();self.pending=true;self.started=Some(Instant::now());
                #[cfg(windows)]{self.browser=None;}
            }
            Err(error)=>self.status=format!("Could not connect: {error} Check the server and retry Connect."),
        }
    }
    fn fail(&mut self,error:String){self.generation+=1;self.pending=false;self.connected=false;self.loading=false;self.status=error;#[cfg(windows)]{self.browser=None;}}
    fn apply(&mut self,event:Event){match event{
        Event::Complete(generation,success,url,error)if generation==self.generation=>{
            if success&&self.url.as_ref().is_some_and(|selected|model::navigation_allowed(selected,&url)){
                self.loading=false;self.connected=true;self.current_url=url.clone();self.status="Connected · HMR/live reload comes from your app server; use Reload for static servers.".into();self.history.remember(&url,&self.title);
                #[cfg(windows)]if let Some(browser)=&self.browser{browser.visible(true);}
            }else{self.fail(format!("Load failed: {error}. Start the server, then retry Connect."));}
        }
        Event::Title(generation,title)if generation==self.generation=>{self.title=title;if self.connected{self.history.update_title(&self.current_url,&self.title);}}
        Event::Blocked(generation)if generation==self.generation=>{let status="Navigation outside the selected app origin was blocked. Enter another local URL to switch apps.".to_owned();if self.loading{self.fail(status);}else{self.status=status;}}
        _=>{}
    }}
}
pub fn connect(s:&mut State,tx:&mut Tx){let value=s.input.text.clone();s.begin(&value);tx.request_poll();}
pub fn reload(s:&mut State,tx:&mut Tx){
    #[cfg(windows)]if let(Some(browser),Some(url))=(&s.browser,&s.url){
        browser.visible(false);let result=browser.navigate(url);s.connected=false;s.loading=true;s.pending=false;s.history_open=false;s.started=Some(Instant::now());s.status="Connecting…".into();
        if let Err(error)=result{s.fail(error);}tx.request_poll();return;
    }
    if let Some(url)=&s.url{let value=url.to_string();s.begin(&value);tx.request_poll();}
}
pub fn devtools(s:&mut State,_:&mut Tx){#[cfg(windows)]if s.connected{if let Some(browser)=&s.browser{browser.devtools();}}#[cfg(not(windows))]let _=s;}
pub fn select_history(s:&mut State,index:usize,tx:&mut Tx){if let Some(entry)=s.matches().get(index){s.input.replace_text(&entry.url);s.history_open=false;s.selected=None;tx.focus("preview-url",true);}}
fn poll(s:&mut State,_now:f64,tx:&mut Tx)->bool{
    let mut changed=false;
    for _ in 0..64{
        let Ok(event)=s.events.try_recv()else{break;};
        #[cfg(windows)]
        if let Event::Key(generation,key)=event {
            use threaddeck_html_windows::app_preview::Shortcut;
            if generation!=s.generation || !s.connected {continue;}
            if matches!(key,Shortcut::DevTools) {devtools(s,tx);continue;}
            if let Some(browser)=&s.browser && browser.focus_toolbar().is_ok() {
                match key {
                    Shortcut::Address => ui::address(s,tx),
                    Shortcut::Next => tx.focus("preview-url",true),
                    Shortcut::Previous => tx.focus("preview-phone",true),
                    Shortcut::DevTools => unreachable!(),
                }
                changed=true;
            }
            continue;
        }
        s.apply(event);changed=true;
    }
    if let Some(commands)=&s.commands{for _ in 0..8{match commands.try_recv(){
        Ok(None)=>{tx.close_window();changed=true;},
        Ok(Some(model::Command::Focus))=>{if let Some(window)=&s.window{window.show();window.focus();}},
        Ok(Some(model::Command::Theme{theme}))=>{s.preferences=theme.preferences();changed=true;},Err(_)=>break,
    }}}
    #[cfg(windows)]{
        if s.pending&&s.slot.in_window(){
            if s.profile.is_none(){match tempfile::Builder::new().prefix("threaddeck-local-app-private-").tempdir(){Ok(profile)=>s.profile=Some(profile),Err(error)=>{s.fail(error.to_string());return true;}}}
            if let(Some(url),Some(profile),Some(wake))=(&s.url,&s.profile,&s.wake){
                let result=browser::Browser::new(&s.slot,profile.path(),url,s.port,s.generation,s.send.clone(),wake.clone(),s.bounds);
                s.pending=false;changed=true;match result{Ok(browser)=>s.browser=Some(browser),Err(error)=>s.fail(format!("Could not connect: {error}. Check WebView2 and retry Connect."))}
            }
        }
        if let Some(browser)=&mut s.browser{if let Err(error)=browser.resize(s.bounds){s.fail(error);changed=true;}}
    }
    if s.loading&&s.started.is_some_and(|at|at.elapsed()>Duration::from_secs(30)){s.fail("Could not connect: loading timed out. Check the server and retry Connect.".into());changed=true;}
    if s.pending||s.loading{tx.wake_after(Duration::from_millis(50));}changed
}
#[cfg(windows)]static CONFIGURATION:std::sync::OnceLock<model::Configuration>=std::sync::OnceLock::new();
#[cfg(windows)]fn initial()->State{State::new(CONFIGURATION.get().expect("configuration loaded").clone(),Some(crate::appearance::state_directory().join("app-preview-history.json")))}
#[cfg(windows)]pub fn run()->Result<(),String>{
    use std::io::{BufRead,Read};
    rune::set_app_id("ThreadDeck.Rust");let _=threaddeck_native_windows::initialize();
    let configuration=model::configuration(&mut std::io::stdin())?;let _=CONFIGURATION.set(configuration);
    let mut spec=rune::AppSpec::new("ThreadDeck · Local app preview (experimental)",(1100.0,850.0),initial,ui::view);
    spec.min_size=Some((500.0,360.0));spec.fonts=&[include_bytes!("../../../../public/fonts/JetBrainsMono-Regular.woff2")];spec.families=("JetBrains Mono","JetBrains Mono");spec.poll=Some(poll);
    spec.setup=Some(|s,wake|{
        s.hush=Some(Hush::load(s.scene,&rune::ImageCache::new(wake.clone())));
        s.wake=Some(wake.clone());let(send,receive)=mpsc::channel();s.commands=Some(receive);
        std::thread::spawn(move||{
            let mut input=std::io::BufReader::new(std::io::stdin());loop{
                let mut line=vec![];let result=input.by_ref().take(4097).read_until(b'\n',&mut line);
                if !matches!(result,Ok(n)if n>0&&n<=4096)||!line.ends_with(b"\n"){break;}
                let Ok(command)=serde_json::from_slice::<model::Command>(&line)else{break;};if send.send(Some(command)).is_err(){return;}wake();
            }let _=send.send(None);wake();
        });
    });
    let app=rune::App::new(spec).srgb_blend(true).titlebar(rune::Titlebar::new(38.0));let handle=app.handle();
    app.on_ready(move|window|{let window=window.clone();handle.update(move|s,tx|{s.window=Some(window);tx.focus("preview-url",true);});}).run();Ok(())
}

#[cfg(test)]mod tests{
    use super::*;
    fn state()->State{State::new(model::Configuration{dashboard_port:4444,theme:Default::default(),scene:Default::default()},None)}
    #[test]
    fn all_hush_assets_decode_at_native_pixel_size() {
        let (tx,rx) = mpsc::channel();
        let cache = rune::ImageCache::new(Arc::new(move || { let _ = tx.send(()); }));
        use model::Scene::*;
        for scene in [Sleep,Watch,Lofi,Fishing] {
            let art = Hush::load(scene,&cache);
            for image in [art.still,art.animated] {
                while image.size().is_none() && image.error().is_none() {
                    rx.recv_timeout(Duration::from_secs(5)).unwrap();
                }
                assert_eq!(image.size(),Some([160,96]),"{:?}",image.error());
            }
        }
    }
    #[test]fn late_connections_and_titles_cannot_replace_a_new_target(){let mut s=state();s.begin("3000");let old=s.generation;s.begin("3001");let current=s.generation;s.apply(Event::Complete(old,true,"http://127.0.0.1:3000/".into(),String::new()));assert!(!s.connected);assert!(s.history.entries.is_empty());s.apply(Event::Complete(current,true,"http://127.0.0.1:3001/".into(),String::new()));assert!(s.connected);assert_eq!(s.history.entries.len(),1);s.apply(Event::Title(old,"Wrong app".into()));assert!(s.title.is_empty());}
    #[test]fn failure_requires_an_explicit_retry_and_does_not_write_history(){let mut s=state();s.begin("3000");let revision=s.generation;s.fail("Fixture failure".into());s.apply(Event::Complete(revision,true,"http://127.0.0.1:3000/".into(),String::new()));assert!(!s.connected);assert!(!s.pending);assert!(s.history.entries.is_empty());s.begin("3000");assert!(s.pending&&s.loading);}
    #[test]fn blocked_in_app_navigation_preserves_the_current_page(){let mut s=state();s.begin("3000");s.apply(Event::Complete(s.generation,true,"http://127.0.0.1:3000/".into(),String::new()));s.apply(Event::Blocked(s.generation));assert!(s.connected);assert!(s.status.contains("was blocked"));assert_eq!(s.history.entries.len(),1);}
}
