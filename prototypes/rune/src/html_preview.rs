//! Owns an isolated static renderer process. The app itself never links WebView2.
pub const LIMIT: usize = 10 * 1024 * 1024;

pub fn is_html(filename: &str) -> bool {
    filename.rsplit('.').next().is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
}

/// Dropping the sender closes the input lifeline; the standalone helper destroys
/// its WebView on EOF, including on selection changes and parent process exit.
pub enum Event { Ready, Closed, Failed(String) }
pub struct Renderer { child: Option<std::process::Child>, shutdown: Option<std::sync::mpsc::Sender<()>>, ready: std::sync::mpsc::Receiver<()> }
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
    pub fn poll(&mut self) -> Option<Event> {
        match self.child.as_mut()?.try_wait() {
            Ok(Some(code)) => Some(if code.success() { Event::Closed } else { Event::Failed("Isolated HTML renderer unavailable. Keep using Source or download; the companion or WebView2 runtime may be missing.".into()) }),
            Ok(None) => self.ready.try_recv().ok().map(|_| Event::Ready),
            Err(error) => Some(Event::Failed(format!("Could not inspect isolated preview: {error}"))),
        }
    }
}

pub fn launch(html: String) -> Result<Renderer, String> {launch_named(html,"HTML attachment")}
pub fn launch_named(html: String,title:&str) -> Result<Renderer, String> {
    if html.len() > LIMIT { return Err("HTML previews are limited to 10 MiB".into()); }
    #[cfg(not(windows))]
    { let _ = (html,title); Err("Isolated rendering currently requires Windows WebView2. Source and download remain available.".into()) }
    #[cfg(windows)]
    {
        use std::{io::{Read, Write}, process::{Command, Stdio}};
        let app = std::env::current_exe().map_err(|e| e.to_string())?;
        let directory=app.parent().ok_or("Application directory unavailable")?;
        let bundled=directory.join(format!("{}-html-preview.exe",app.file_stem().unwrap_or_default().to_string_lossy()));
        let helper=if bundled.is_file(){bundled}else{directory.join("threaddeck-html-preview.exe")};
        let title:String=title.chars().filter(|c|!c.is_control()).take(180).collect();
        let mut child = Command::new(helper).arg("--title").arg(title).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
            .spawn().map_err(|e| format!("Could not start isolated HTML companion: {e}. Source and download remain available."))?;
        let input = child.stdin.take().ok_or("HTML renderer input unavailable")?;
        let output = child.stdout.take().ok_or("HTML renderer acknowledgement unavailable")?;
        let (ack, ready) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut bytes = [0; 6];
            if output.take(6).read_exact(&mut bytes).is_ok() && bytes == *b"ready\n" { let _ = ack.send(()); }
        });
        let (shutdown, stop) = std::sync::mpsc::channel();
        // Transfer off the UI thread, then retain the pipe as a lifetime signal.
        std::thread::spawn(move || {
            let mut input = input;
            let _ = input.write_all(&(html.len() as u64).to_le_bytes()).and_then(|_| input.write_all(html.as_bytes()));
            let _ = stop.recv();
        });
        Ok(Renderer { child: Some(child), shutdown: Some(shutdown), ready })
    }
}

#[cfg(test)]
mod tests {
    #[test] fn html_extensions_are_explicit() {
        assert!(super::is_html("report.HTML")); assert!(super::is_html("report.htm"));
        assert!(!super::is_html("report.html.txt")); assert!(!super::is_html("report.svg"));
    }
}
