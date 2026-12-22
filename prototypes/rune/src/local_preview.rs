//! Own a dedicated Rune preview window; no browser engine enters the chat process.
#[path="app_preview/model.rs"] mod model;
pub use model::Rotation;
use crate::State;
use std::{process::Child,sync::mpsc};
pub struct Host { child:Option<Child>,commands:Option<mpsc::Sender<model::Command>>,theme:String }
impl Drop for Host{
    fn drop(&mut self){self.commands.take();if let Some(mut child)=self.child.take(){std::thread::spawn(move||{for _ in 0..50{if child.try_wait().ok().flatten().is_some(){return;}std::thread::sleep(std::time::Duration::from_millis(100));}let _=child.kill();let _=child.wait();});}}
}
pub fn open(s:&mut State,tx:&mut rune::Tx){
    if s.demo||s.replay_mode{s.shell.error=Some("Local app preview is unavailable in synthetic replay. No browser or server was started.".into());return;}
    if let Some(host)=&mut s.local_preview{if host.child.as_mut().is_some_and(|child|matches!(child.try_wait(),Ok(None))){if let Some(send)=&host.commands{if send.send(model::Command::Focus).is_ok(){return;}}}}s.local_preview=None;
    match launch(s){Ok(host)=>{s.local_preview=Some(host);tx.request_poll();},Err(error)=>s.shell.error=Some(error)}
}
fn launch(s:&mut State)->Result<Host,String>{
    #[cfg(not(windows))]{let _=s;Err("Local app preview currently requires Windows WebView2.".into())}
    #[cfg(windows)]{
        use std::{io::Write,process::{Command,Stdio}};
        let app=std::env::current_exe().map_err(|e|e.to_string())?;let directory=app.parent().ok_or("Application directory unavailable")?;
        let bundled=directory.join(format!("{}-app-preview.exe",app.file_stem().unwrap_or_default().to_string_lossy()));
        let helper=if bundled.is_file(){bundled}else{directory.join("threaddeck-app-preview.exe")};
        let configuration=model::Configuration{dashboard_port:s.port,theme:model::Theme::from_preferences(&s.preferences),scene:s.preview_rotation.next()};
        let bytes=serde_json::to_vec(&configuration).map_err(|e|e.to_string())?;let theme=serde_json::to_string(&configuration.theme).map_err(|e|e.to_string())?;
        let mut child=Command::new(helper).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e|format!("Could not open local app preview: {e}"))?;
        let mut input=child.stdin.take().ok_or("Preview lifeline unavailable")?;let(send,receive)=mpsc::channel::<model::Command>();
        std::thread::spawn(move||{
            if input.write_all(&(bytes.len()as u64).to_le_bytes()).and_then(|_|input.write_all(&bytes)).is_err(){return;}
            while let Ok(command)=receive.recv(){let Ok(mut bytes)=serde_json::to_vec(&command)else{break;};bytes.push(b'\n');if input.write_all(&bytes).and_then(|_|input.flush()).is_err(){break;}}
        });Ok(Host{child:Some(child),commands:Some(send),theme})
    }
}
pub fn poll(s:&mut State,tx:&mut rune::Tx)->bool{
    let Some(host)=&mut s.local_preview else{return false;};
    let Some(child)=&mut host.child else{return false;};
    match child.try_wait(){Ok(Some(status))=>{if !status.success(){s.shell.error=Some("Local app preview closed unexpectedly. The companion or WebView2 runtime may be unavailable.".into());}s.local_preview=None;true},Err(error)=>{s.shell.error=Some(error.to_string());s.local_preview=None;true},Ok(None)=>{
        if let Ok(theme)=serde_json::to_string(&model::Theme::from_preferences(&s.preferences)){if theme!=host.theme{if let Some(send)=&host.commands{let _=send.send(model::Command::Theme{theme:model::Theme::from_preferences(&s.preferences)});}host.theme=theme;}}
        tx.wake_after(std::time::Duration::from_millis(250));false
    }}
}
