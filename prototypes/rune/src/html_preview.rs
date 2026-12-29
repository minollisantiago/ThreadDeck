//! Owns a consent-scoped HTML renderer process. The app never links WebView2.
pub const LIMIT: usize = 10 * 1024 * 1024;

pub fn is_html(filename: &str) -> bool {
    filename.rsplit('.').next().is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
}

/// Dropping the sender closes the input lifeline; the standalone helper destroys
/// its WebView on EOF, including on selection changes and parent process exit.
#[derive(Clone,Copy)]pub enum BrowserKey{Escape,Next,Previous}
pub enum Event { Ready, Closed, Failed(String),Key(BrowserKey) }
pub struct Renderer { child: Option<std::process::Child>, shutdown: Option<std::sync::mpsc::SyncSender<bool>>, events: std::sync::mpsc::Receiver<Event>,started:std::time::Instant,announced:bool }
impl Drop for Renderer {
    fn drop(&mut self) {
        self.shutdown.take();
        if let Some(mut child) = self.child.take() {
            // Graceful WebView shutdown first. Only this exact owned helper can
            // be terminated if its engine stops responding; never scan processes.
            std::thread::spawn(move || {
                for _ in 0..50 {
                    if child.try_wait().ok().flatten().is_some() { return; }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                let _ = child.kill(); let _ = child.wait();
            });
        }
    }
}
impl Renderer {
    pub fn focus(&self,previous:bool){if let Some(sender)=&self.shutdown{let _=sender.try_send(previous);}}
    pub fn poll(&mut self) -> Option<Event> {
        match self.child.as_mut()?.try_wait() {
            Ok(Some(code)) => Some(if code.success() { Event::Closed } else { Event::Failed("Isolated HTML renderer unavailable. Keep using Source or download; the companion or WebView2 runtime may be missing.".into()) }),
            Ok(None) => match self.events.try_recv().ok(){
                Some(Event::Ready)=>{self.announced=true;Some(Event::Ready)},
                Some(event)=>Some(event),
                None if !self.announced&&self.started.elapsed()>std::time::Duration::from_secs(30)=>Some(Event::Failed("HTML renderer did not acknowledge the selected mode. Update the companion; no automatic retry will run.".into())),
                None=>None,
            },
            Err(error) => Some(Event::Failed(format!("Could not inspect isolated preview: {error}"))),
        }
    }
}

pub fn launch(html: String) -> Result<Renderer, String> {launch_named(html,"HTML attachment")}
pub fn launch_named(html: String,title:&str) -> Result<Renderer, String> {
    launch_mode(html,title,crate::html_policy::Mode::Safe,43127)
}
pub fn launch_mode(html:String,title:&str,mode:crate::html_policy::Mode,dashboard_port:u16)->Result<Renderer,String>{
    launch_process(html.into_bytes(),title,mode,dashboard_port,None,None)
}
#[derive(Clone,Copy)]struct Embedding{parent:isize,pid:u32,accent:&'static str}
pub fn launch_embedded(payload:impl Into<Vec<u8>>,title:&str,mode:crate::html_policy::Mode,dashboard_port:u16,slot:&rune::NativeView,wake:Option<std::sync::Arc<dyn Fn()+Send+Sync>>,accent:&'static str)->Result<Renderer,String>{
    #[cfg(windows)]{
        use rune::raw_window_handle::{HasWindowHandle,RawWindowHandle};
        let handle=slot.window_handle().map_err(|e|e.to_string())?;
        let RawWindowHandle::Win32(handle)=handle.as_raw()else{return Err("Embedded HTML requires a Windows native container".into());};
        let embedding=Embedding{parent:handle.hwnd.get(),pid:std::process::id(),accent};
        threaddeck_native_windows::html_parent_bounds(embedding.parent,embedding.pid)?;
        launch_process(payload.into(),title,mode,dashboard_port,Some(embedding),wake)
    }
    #[cfg(not(windows))]{let _=(payload,title,mode,dashboard_port,slot,wake,accent);Err("Embedded rendering currently requires Windows WebView2. Download remains available.".into())}
}
fn launch_process(payload:Vec<u8>,title:&str,mode:crate::html_policy::Mode,dashboard_port:u16,embedding:Option<Embedding>,wake:Option<std::sync::Arc<dyn Fn()+Send+Sync>>)->Result<Renderer,String>{
    if payload.len() > LIMIT { return Err("Embedded previews are limited to 10 MiB".into()); }
    #[cfg(not(windows))]
    { let _ = (payload,title,mode,dashboard_port,embedding,wake); Err("Isolated rendering currently requires Windows WebView2. Source and download remain available.".into()) }
    #[cfg(windows)]
    {
        use std::{io::{BufRead,Read, Write}, process::{Command, Stdio}};
        let app = std::env::current_exe().map_err(|e| e.to_string())?;
        let directory=app.parent().ok_or("Application directory unavailable")?;
        let bundled=directory.join(format!("{}-html-preview.exe",app.file_stem().unwrap_or_default().to_string_lossy()));
        let helper=if bundled.is_file(){bundled}else{directory.join("threaddeck-html-preview.exe")};
        if embedding.is_some(){
            if std::fs::metadata(&helper).map_err(|e|format!("Could not start isolated HTML companion: {e}"))?.len()>128*1024*1024{return Err("HTML companion is unexpectedly large; update the installed build.".into());}
            let bytes=std::fs::read(&helper).map_err(|e|format!("Could not start isolated HTML companion: {e}"))?;
            let protocol=if mode.video_mime().is_some(){mode.embedded_acknowledgement()}else{crate::html_policy::EMBED_PROTOCOL};
            if !bytes.windows(protocol.len()).any(|part|part==protocol){return Err("Update the preview companion to support this embedded preview.".into());}
        }
        let title:String=title.chars().filter(|c|!c.is_control()).take(180).collect();
        let mut command=Command::new(helper);command.arg("--title").arg(title).arg("--mode").arg(mode.argument()).arg("--dashboard-port").arg(dashboard_port.to_string());
        if let Some(parent)=embedding{
            command.arg("--embed-parent").arg(parent.parent.to_string()).arg("--parent-pid").arg(parent.pid.to_string());
            if mode.video_mime().is_some(){command.env("THREADDECK_VIDEO_ACCENT",parent.accent);}
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
            .spawn().map_err(|e| format!("Could not start isolated HTML companion: {e}. Source and download remain available."))?;
        let input = child.stdin.take().ok_or("HTML renderer input unavailable")?;
        let output = child.stdout.take().ok_or("HTML renderer acknowledgement unavailable")?;
        let (send, events) = std::sync::mpsc::sync_channel(16);
        std::thread::spawn(move || {
            let mut output=std::io::BufReader::new(output);
            let expected=if embedding.is_some(){mode.embedded_acknowledgement()}else{mode.acknowledgement()};let mut bytes=vec![0;expected.len()];
            let result=output.read_exact(&mut bytes).map_err(|e|format!("HTML renderer mode acknowledgement unavailable: {e}"))
                .and_then(|_|if bytes==expected{Ok(())}else{Err("HTML renderer acknowledged a different mode; update its companion.".into())});
            let failed=result.is_err();let event=match result{Ok(())=>Event::Ready,Err(error)=>Event::Failed(error)};
            if send.send(event).is_err(){return;}if let Some(wake)=&wake{wake();}if failed||embedding.is_none(){return;}
            loop{let mut line=vec![];let result=std::io::Read::by_ref(&mut output).take(33).read_until(b'\n',&mut line);
                let event=match(result,line.as_slice()){(Ok(0),_)=>break,(Ok(_),b"escape\n")=>Event::Key(BrowserKey::Escape),(Ok(_),b"tab-next\n")=>Event::Key(BrowserKey::Next),(Ok(_),b"tab-previous\n")=>Event::Key(BrowserKey::Previous),_=>Event::Failed("Invalid embedded HTML host event".into())};
                let failed=matches!(event,Event::Failed(_));if send.send(event).is_err(){break;}if let Some(wake)=&wake{wake();}if failed{break;}
            }
        });
        let (shutdown, stop) = std::sync::mpsc::sync_channel(8);
        // Transfer off the UI thread, then retain the pipe as a lifetime signal.
        std::thread::spawn(move || {
            let mut input = input;
            if input.write_all(&(payload.len() as u64).to_le_bytes()).and_then(|_| input.write_all(&payload)).is_err(){return;}
            drop(payload);
            for previous in stop{if input.write_all(if previous{b"focus-previous\n"}else{b"focus-next\n"}).is_err(){break;}}
        });
        Ok(Renderer { child: Some(child), shutdown: Some(shutdown), events,started:std::time::Instant::now(),announced:false })
    }
}

#[cfg(test)]
mod tests {
    #[test] fn html_extensions_are_explicit() {
        assert!(super::is_html("report.HTML")); assert!(super::is_html("report.htm"));
        assert!(!super::is_html("report.html.txt")); assert!(!super::is_html("report.svg"));
    }
}
