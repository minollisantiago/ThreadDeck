//! Local preview contracts, independent of a browser or dashboard connection.
use crate::appearance::{Dark, Light, Mode, Palette, Preferences};
use serde::{Deserialize, Serialize};
use std::{io::Read, path::PathBuf};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme { pub mode: Mode, pub palette: Palette, pub dark: Dark, pub light: Light }
impl Theme {
    pub fn from_preferences(p:&Preferences)->Self{Self{mode:p.mode,palette:p.palette,dark:p.dark,light:p.light}}
    pub fn preferences(&self)->Preferences{Preferences{mode:self.mode,palette:self.palette,dark:self.dark,light:self.light,..Default::default()}}
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Configuration { pub dashboard_port:u16, pub theme:Theme, #[serde(default)] pub scene: Scene }

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all="lowercase")]
pub enum Scene {
    #[default]
    Sleep,
    Watch,
    Lofi,
    Fishing,
}

// Keep the draw in the parent: the preview helper exits on every close.
#[derive(Default)]
pub struct Rotation {
    remaining: Vec<Scene>,
    last: Option<Scene>,
}

impl Rotation {
    pub fn next(&mut self) -> Scene {
        if self.remaining.is_empty() {
            self.remaining.extend([Scene::Sleep, Scene::Watch, Scene::Lofi, Scene::Fishing]);
            // Set the last draw aside for the first pick of the new round.
            if let Some(i) = self.remaining.iter().position(|s| Some(*s) == self.last) {
                self.remaining.swap(i, 3);
            }
        }
        let count = self.remaining.len() - usize::from(self.remaining.last() == self.last.as_ref());
        let pick = uuid::Uuid::new_v4().as_u128() % count as u128;
        let scene = self.remaining.swap_remove(pick as usize);
        self.last = Some(scene);
        scene
    }
}
#[derive(Serialize, Deserialize)]
#[serde(tag="command",rename_all="lowercase",deny_unknown_fields)]
pub enum Command { Focus, Theme{theme:Theme} }
pub fn configuration(reader:&mut impl Read)->Result<Configuration,String>{
    let mut size=[0;8];reader.read_exact(&mut size).map_err(|e|e.to_string())?;
    let size=u64::from_le_bytes(size);if size==0||size>4096{return Err("Invalid preview configuration size".into());}
    let mut data=vec![0;size as usize];reader.read_exact(&mut data).map_err(|e|e.to_string())?;
    let configuration:Configuration=serde_json::from_slice(&data).map_err(|e|e.to_string())?;
    if configuration.dashboard_port==0{return Err("Dashboard port unavailable".into());}Ok(configuration)
}
pub fn preview_url(value:&str,dashboard_port:u16)->Result<url::Url,String>{
    if value.len()>4096{return Err("Enter a local port or HTTP(S) URL.".into());}
    let input=value.trim();
    let address=if !input.is_empty()&&input.bytes().all(|c|c.is_ascii_digit()){format!("http://127.0.0.1:{input}")}
        else if ["localhost:","127.0.0.1:","[::1]:"].iter().any(|prefix|input.starts_with(prefix)){format!("http://{input}")}else{input.to_owned()};
    let parsed=url::Url::parse(&address).map_err(|_|"Enter a local port, such as 5173, or a loopback HTTP(S) URL.".to_owned())?;
    let local=match parsed.host(){Some(url::Host::Domain(name))=>name=="localhost",Some(url::Host::Ipv4(ip))=>ip==std::net::Ipv4Addr::LOCALHOST,Some(url::Host::Ipv6(ip))=>ip==std::net::Ipv6Addr::LOCALHOST,_=>false};
    if !["http","https"].contains(&parsed.scheme())||!local||!parsed.username().is_empty()||parsed.password().is_some(){return Err("Only loopback HTTP(S) URLs without credentials are supported.".into());}
    let port=parsed.port_or_known_default().ok_or("Choose a port between 1 and 65535.")?;
    if port==0{return Err("Choose a port between 1 and 65535.".into());}
    if port==dashboard_port{return Err("Choose your app port, not the ThreadDeck dashboard port.".into());}Ok(parsed)
}
pub fn navigation_allowed(selected:&url::Url,target:&str)->bool{url::Url::parse(target).is_ok_and(|url|url.origin()==selected.origin()&&url.username().is_empty()&&url.password().is_none())}
pub fn resource_allowed(target:&str,dashboard_port:u16)->bool{url::Url::parse(target).is_ok_and(|url|match url.scheme(){"http"|"https"|"ws"|"wss"=>url.port_or_known_default()!=Some(dashboard_port),"data"|"blob"=>true,"about"=>target=="about:blank",_=>false})}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Entry { pub url:String,pub name:String,pub last_connected_at:u64 }
#[derive(Default,Serialize,Deserialize)]
struct Saved { version:u8,entries:Vec<Entry> }
pub struct History { pub entries:Vec<Entry>,pub warning:Option<String>,path:Option<PathBuf>,port:u16 }
fn clean_name(value:&str,url:&url::Url)->String{
    let name=value.chars().map(|c|if c.is_control(){' '}else{c}).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect::<String>();
    if name.is_empty()||name.starts_with("http://")||name.starts_with("https://"){url[url::Position::BeforeHost..url::Position::AfterPort].to_owned()}else{name}
}
fn history_url(value:&str,port:u16)->Result<url::Url,String>{let mut url=preview_url(value,port)?;url.set_query(None);url.set_fragment(None);Ok(url)}
impl History {
    pub fn new(path:Option<PathBuf>,port:u16)->Self{
        let mut result=Self{entries:vec![],warning:None,path,port};
        if let Some(path)=&result.path{
            if let Ok(file)=std::fs::File::open(path){if file.metadata().is_ok_and(|m|m.len()<=256*1024){
                let mut bytes=vec![];if file.take(256*1024+1).read_to_end(&mut bytes).is_ok(){if let Ok(saved)=serde_json::from_slice::<Saved>(&bytes){if saved.version==1{
                    for entry in saved.entries.into_iter().take(100){if let Ok(url)=history_url(&entry.url,port){if !result.entries.iter().any(|old|old.url==url.as_str()){result.entries.push(Entry{url:url.to_string(),name:clean_name(&entry.name,&url),last_connected_at:entry.last_connected_at});}}}
                }}}
            }}
        }
        result.entries.sort_by_key(|entry|std::cmp::Reverse(entry.last_connected_at));result.entries.truncate(20);result
    }
    fn save(&mut self){
        use std::io::Write;
        self.warning=None;let Some(path)=&self.path else{return;};
        let result=(||->Result<(),String>{
            std::fs::create_dir_all(path.parent().ok_or("History directory unavailable")?).map_err(|e|e.to_string())?;
            let temporary=path.with_extension(format!("{}.tmp",uuid::Uuid::new_v4()));
            let mut options=std::fs::OpenOptions::new();options.write(true).create_new(true);
            #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;options.mode(0o600);}
            let bytes=serde_json::to_vec(&Saved{version:1,entries:self.entries.clone()}).map_err(|e|e.to_string())?;
            let write=(||->Result<(),String>{let mut file=options.open(&temporary).map_err(|e|e.to_string())?;file.write_all(&bytes).and_then(|_|file.sync_all()).map_err(|e|e.to_string())?;drop(file);std::fs::rename(&temporary,path).map_err(|e|e.to_string())})();
            if write.is_err(){let _=std::fs::remove_file(temporary);}write
        })();
        if result.is_err(){self.warning=Some("Could not save recent connections. Changes are available in this window only.".into());}
    }
    pub fn remember(&mut self,value:&str,title:&str){
        let Ok(url)=history_url(value,self.port)else{return;};let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis().min(u64::MAX as u128)as u64;
        self.entries.retain(|entry|entry.url!=url.as_str());self.entries.insert(0,Entry{url:url.to_string(),name:clean_name(title,&url),last_connected_at:now});self.entries.truncate(20);self.save();
    }
    pub fn update_title(&mut self,value:&str,title:&str){let Ok(url)=history_url(value,self.port)else{return;};if let Some(entry)=self.entries.iter_mut().find(|e|e.url==url.as_str()){let name=clean_name(title,&url);if name!=entry.name{entry.name=name;self.save();}}}
    pub fn clear(&mut self){self.entries.clear();self.save();}
    pub fn matches(&self,query:&str)->Vec<Entry>{let query=query.trim().to_lowercase();self.entries.iter().filter(|entry|format!("{} {}",entry.name,entry.url).to_lowercase().contains(&query)).cloned().collect()}
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn only_explicit_local_app_targets_are_accepted(){
        for value in["5173","localhost:3000/path","127.0.0.1:3000","[::1]:3000","https://localhost/app"]{assert!(preview_url(value,4444).is_ok(),"{value}");}
        for value in["0","65536","4444","http://localhost:4444/path","https://example.com","file:///c:/x","javascript:alert(1)","http://user:pass@localhost:3000","http://127.0.0.2:3000","http://localhost.evil:3000"]{assert!(preview_url(value,4444).is_err(),"{value}");}
    }
    #[test]fn navigation_never_escapes_the_selected_origin(){let url=preview_url("3000",4444).unwrap();assert!(navigation_allowed(&url,"http://127.0.0.1:3000/next"));for value in["http://localhost:3000/","http://127.0.0.1:4444/","https://example.com","about:blank","file:///x"]{assert!(!navigation_allowed(&url,value));}}
    #[test]fn app_resources_allow_hmr_but_not_dashboard_or_local_files(){for url in["http://localhost:3000/main.js","ws://localhost:3000/hmr","https://cdn.example.com/font.woff2","data:image/png;base64,eA=="]{assert!(resource_allowed(url,4444));}for url in["http://localhost:4444/api/chat","http://127.0.0.1:4444/","https://anything:4444/","file:///c:/private","threaddeck-audio://x"]{assert!(!resource_allowed(url,4444));}}
    #[test]fn preview_configuration_is_bounded_and_has_no_app_capability(){let value=serde_json::to_vec(&Configuration{dashboard_port:4444,theme:Default::default(),scene:Scene::Fishing}).unwrap();let packet=[(value.len()as u64).to_le_bytes().as_slice(),value.as_slice()].concat();assert_eq!(configuration(&mut packet.as_slice()).unwrap().scene,Scene::Fishing);assert!(configuration(&mut 4097u64.to_le_bytes().as_slice()).is_err());let bad=br#"{"dashboard_port":4444,"theme":{"mode":"dark","palette":"pink","dark":"original","light":"original"},"url":"https://example.com"}"#;assert!(configuration(&mut[(bad.len()as u64).to_le_bytes().as_slice(),bad].concat().as_slice()).is_err());}
    #[test]
    fn rotation_covers_each_scene_without_adjacent_repeats() {
        let mut bag = Rotation::default();
        let mut last = None;
        for _ in 0..20 {
            let round = std::array::from_fn::<_,4,_>(|_| bag.next());
            assert_ne!(last, Some(round[0]));
            last = Some(round[3]);
            for scene in [Scene::Sleep, Scene::Watch, Scene::Lofi, Scene::Fishing] {
                assert!(round.contains(&scene));
            }
        }
    }
    #[test]fn history_is_bounded_query_free_and_selection_does_not_connect(){let mut history=History::new(None,4444);history.remember("http://localhost:3000/app?token=secret#fragment","My app\n title");assert_eq!(history.entries[0].url,"http://localhost:3000/app");assert_eq!(history.entries[0].name,"My app title");for port in 5000..5030{history.remember(&port.to_string(),"");}assert_eq!(history.entries.len(),20);assert!(history.matches("5030").is_empty());history.clear();assert!(history.entries.is_empty());}
}
