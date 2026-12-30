use crate::{State, client::Attachment};
use rune::{Image, ImageCache, Latest, El, TextStyle, Tx, col, el, row, text};
use std::collections::{HashMap, VecDeque};
use std::time::Duration;
#[path="attachment_ui.rs"] mod presentation;
#[path="inline_video.rs"] mod video;

pub struct Preview {
    video: Option<video::Player>,
    pub worker: Latest<(u64, Result<Vec<u8>, String>)>, pub cache: Option<ImageCache>,
    pub image: Option<Image>, image_pending: bool, pub text: Option<String>, pub title: String,
    pub status: String, pub open: bool, revision: u64, image_type: bool,
    pub opener: String,
    pub file: Option<(String,Attachment)>,
    pub lines: Vec<String>, pub copy_status: Option<String>, pub copying: bool,
    pub text_characters: usize,
    pub html: Option<String>, pub renderer: Option<crate::html_preview::Renderer>, html_type: bool,
    pub html_mode:Option<crate::html_policy::Mode>,html_permission_revision:Option<u64>,
    pub html_slot:rune::NativeView,pub html_bounds:(f32,f32),pub html_rendered:bool,pub html_pending:bool,pub html_ready:bool,pub html_focus_previous:bool,html_key:Option<crate::html_preview::BrowserKey>,
    pub audio: Option<Vec<u8>>, pub player: Option<crate::audio_playback::Player>, audio_mime: Option<&'static str>, waveform: Option<String>,
}
impl Preview {
    pub fn new() -> Self { Self { video: None, worker: Latest::default(), cache: None, image: None, image_pending: false, text: None,
        title: String::new(), status: String::new(), open: false, revision: 0, image_type: false, opener: String::new(),file:None, lines: vec![], copy_status: None, copying: false,text_characters:0, html: None, renderer: None, html_type: false,html_mode:None,html_permission_revision:None,html_slot:rune::NativeView::new(),html_bounds:(0.0,0.0),html_rendered:false,html_pending:false,html_ready:false,html_focus_previous:false,html_key:None, audio: None, player: None, audio_mime: None, waveform: None } }
    pub fn close(&mut self) { self.video = None; self.open = false; self.revision += 1; self.image = None; self.image_pending = false; self.text = None; self.lines.clear(); self.copy_status = None; self.copying = false; self.html = None; self.source(); self.audio = None; self.player = None; self.audio_mime = None; self.waveform = None;self.file=None;self.text_characters=0;self.html_mode=None;self.html_permission_revision=None; }
    pub fn source(&mut self){self.renderer=None;self.html_rendered=false;self.html_pending=false;self.html_ready=false;self.html_key=None;self.html_slot=rune::NativeView::new();self.html_bounds=(0.0,0.0);self.html_focus_previous=false;}
    pub fn html_permission_open(&self)->bool{self.open&&self.html.is_some()&&self.html_permission_revision==Some(self.revision)}
    fn finish_copy(&mut self, revision: u64, result: Result<(), String>) {
        if self.open && self.revision == revision {
            self.copying = false; self.copy_status = Some(match result { Ok(()) => "Preview copied".into(), Err(error) => format!("Could not copy preview: {error}. Try again.") });
        }
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        // Byte transfer and image decoding complete on separate wakes.
        if self.image_pending && self.image.as_ref().is_some_and(|i| i.size().is_some() || i.error().is_some()) {
            self.image_pending = false;
            changed = true;
        }
        if let Some(result) = self.player.as_mut().and_then(|player| player.poll()) {
            changed = true;
            self.status = match result {
                crate::audio_playback::Event::Ready => "Audio player ready in a separate window · press Play there · closing this preview stops playback".into(),
                crate::audio_playback::Event::Update(_) => self.status.clone(),
                crate::audio_playback::Event::Closed => { self.player = None; "Audio player closed · reopen to play again".into() },
                crate::audio_playback::Event::Failed(error) => { self.player = None; error },
            };
        }
        if let Some(result) = self.renderer.as_mut().and_then(|renderer| renderer.poll()) {
            changed = true;
            self.status = match result {
                crate::html_preview::Event::Ready => {self.html_ready=true;if self.html_mode==Some(crate::html_policy::Mode::Interactive){"Embedded interactive HTML loaded · scripts and network enabled"}else{"Embedded static HTML loaded · no scripts or network"}.into()},
                crate::html_preview::Event::Closed => { self.renderer = None;self.html_ready=false;self.html_slot=rune::NativeView::new();self.html_bounds=(0.0,0.0); "HTML renderer closed · Source and explicit Preview retry remain available".into() },
                crate::html_preview::Event::Failed(error) => { self.renderer = None;self.html_ready=false;self.html_slot=rune::NativeView::new();self.html_bounds=(0.0,0.0); error },
                crate::html_preview::Event::Key(key)=>{self.html_key=Some(key);self.status.clone()},
            };
        }
        let Some((revision, result)) = self.worker.take() else { return changed; };
        if revision != self.revision { return changed; }
        if let Some(video) = &mut self.video { video.loaded(result); return true; }
        if !self.open { return changed; }
        match result {
            Ok(bytes) if self.audio_mime.is_some() => { self.audio = Some(bytes); self.status = "Audio ready · open the player, then explicitly press Play · playback never transcribes or sends".into(); }
            Ok(bytes) if self.image_type => {
                if let Some(cache) = &self.cache {
                    self.image = Some(cache.load_scaled(bytes, 4096.0, 1.0));
                    self.status = "Image preview · open attachment for full size".into();
                } else { self.image_pending = false; self.status = "Image preview unavailable".into(); }
            }
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => {
                    if self.html_type { self.html = Some(text.clone()); }
                    let count = text.chars().count(); let shown: String = text.chars().take(32_000).collect();
                    self.text_characters=count;
                    self.lines = shown.split('\n').map(|line| line.trim_end_matches('\r').to_owned()).collect();
                    self.status = if count > 32_000 { format!("Text preview · first 32,000 of {count} characters · Copy copies only this preview") }
                        else { format!("Text preview · {} {}", self.lines.len(),if self.lines.len()==1{"line"}else{"lines"}) }; self.text = Some(shown);
                }
                Err(_) => self.status = "Not a UTF-8 text file. Use Open attachment to download.".into(),
            },
            Err(e) => { self.image_pending = false; self.status = e; },
        }
        true
    }
}

pub fn copy_preview(s: &mut State, tx: &mut Tx) {
    let Some(source) = s.preview.text.clone() else { return; }; if s.preview.copying { return; }
    s.preview.copying = true; s.preview.copy_status = None; let revision = s.preview.revision;
    tx.copy_then(source, move |s: &mut State, result, _| {
        s.preview.finish_copy(revision, result.map_err(|error| error.to_string()));
    });
}

pub fn render_html(s: &mut State,tx:&mut Tx) {
    if s.preview.renderer.is_some()||s.preview.html_pending {tx.focus("preview-html-view",true);return;}
    if !s.preview.open||s.preview.html.is_none(){return;}
    if s.preview.html_mode.is_none(){request_html_permission(s,tx);}else{launch_html(s);}
}
pub fn request_html_permission(s:&mut State,tx:&mut Tx){
    if !s.preview.open||s.preview.html.is_none(){return;}
    s.preview.html_permission_revision=Some(s.preview.revision);tx.focus("html-preview-safe",true);
}
pub fn choose_html_mode(s:&mut State,mode:crate::html_policy::Mode,tx:&mut Tx){
    if !s.preview.html_permission_open(){return;}
    s.preview.html_permission_revision=None;s.preview.html_mode=Some(mode);
    tx.focus("preview-source",true);launch_html(s);
}
pub fn use_safe_html(s:&mut State,tx:&mut Tx){
    if !s.preview.open||s.preview.html.is_none(){return;}
    s.preview.html_permission_revision=None;s.preview.html_mode=Some(crate::html_policy::Mode::Safe);
    tx.focus("preview-source",true);launch_html(s);
}
fn launch_html(s:&mut State){
    let Some(mode)=s.preview.html_mode else{return;};
    s.preview.source();
    s.preview.html_rendered=true;s.preview.html_ready=false;s.preview.html_pending=!s.demo;
    s.preview.status=if s.demo{format!("{} HTML mode selected · offline fixture",mode.argument())}else{format!("Loading embedded {} HTML preview…",mode.argument())};
}
pub fn poll_preview(s:&mut State,tx:&mut Tx)->bool{
    let mut changed=s.preview.poll();
    changed |= video::poll(s,tx);
    if s.preview.open&&s.preview.html_pending{
        // A Safe/Unsafe replacement can mount a new NativeView at identical
        // geometry, so Rune need not emit another on_layout callback. Readiness
        // comes from the mounted host, not stale/reset layout bookkeeping; the
        // launcher validates its actual Win32 client bounds before embedding.
        if s.preview.html_slot.in_window(){
            s.preview.html_pending=false;changed=true;
            if let(Some(html),Some(mode))=(s.preview.html.clone(),s.preview.html_mode){
                match crate::html_preview::launch_embedded(html,&s.preview.title,mode,s.port,&s.preview.html_slot,s.desktop_waker.clone(),s.preferences.palette.css()){
                    Ok(renderer)=>s.preview.renderer=Some(renderer),Err(error)=>s.preview.status=error,
                }
            }
        }else{tx.wake_after(Duration::from_millis(16));}
    }
    if let Some(key)=s.preview.html_key.take(){
        if s.preview.open&&s.preview.html_rendered&&!s.preview.html_permission_open()&&s.shell.popup.is_none()&&s.controls.stop_thread.is_none()&&!s.rename.open&&!s.choosing_project&&!s.project_browser.open&&!s.pins.limit_open&&!crate::responsive::is_open(s){
            match key{
                crate::html_preview::BrowserKey::Escape=>crate::attachment_preview::close(s,tx),
                crate::html_preview::BrowserKey::Next=>tx.focus("preview-change-mode",true),
                crate::html_preview::BrowserKey::Previous=>tx.focus(if s.downloads.busy||s.preview.file.as_ref().is_none_or(|(_,f)|f.size>50*1024*1024){"preview-source"}else{"download-preview"},true),
            }changed=true;
        }
    }changed
}

pub fn play_audio(s: &mut State, _: &mut Tx) {
    if s.preview.player.is_some() { return; }
    let (Some(bytes), Some(mime)) = (s.preview.audio.clone(), s.preview.audio_mime) else { return; };
    match crate::audio_playback::launch(bytes, mime, &s.preferences, s.preview.waveform.clone()) {
        Ok(player) => { s.preview.player = Some(player); s.preview.status = "Opening audio player · no microphone, transcription or sending · close this preview to stop".into(); }
        Err(error) => s.preview.status = error,
    }
}

pub fn open(s: &mut State, message: &str, attachment: &Attachment) {
    let Some(thread) = s.thread.clone() else { return; };
    if s.demo || ![thread.as_str(), message, attachment.id.as_str()].iter().all(|id|
        (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())) { return; }
    s.preview.close(); s.preview.open = true; s.preview.title = attachment.filename.clone();
    s.preview.opener = format!("preview-{}", attachment.id);
    s.preview.file=Some((message.to_owned(),attachment.clone()));
    s.preview.image_type = is_image(attachment);
    s.preview.html_type = crate::html_preview::is_html(&attachment.filename);
    s.preview.audio_mime = crate::audio_playback::mime(&attachment.filename, attachment.content_type.as_deref());
    s.preview.waveform = attachment.waveform.clone();
    let text = document_type(attachment);
    let limit = if s.preview.audio_mime.is_some() { crate::audio_playback::LIMIT } else if s.preview.image_type || s.preview.html_type { crate::html_preview::LIMIT } else { 128 * 1024 };
    if (!text && !s.preview.image_type && s.preview.audio_mime.is_none()) || attachment.size > limit as u64 {
        s.preview.status = "Preview unavailable for this type/size. Use Open attachment to download.".into(); return;
    }
    s.preview.status = "Loading attachment…".into();
    s.preview.image_pending = s.preview.image_type;
    let path = format!("/api/chat/threads/{thread}/messages/{message}/attachments/{}", attachment.id);
    s.preview.worker.request((s.port, path, s.preview.revision, limit), |(port, path, revision, limit)| {
        let result = (|| {
            let config = ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(Duration::from_secs(30))).build();
            let mut response = ureq::Agent::new_with_config(config).get(format!("http://127.0.0.1:{port}{path}"))
                .call().map_err(|e| e.to_string())?;
            response.body_mut().with_config().limit(limit as u64).read_to_vec().map_err(|e| e.to_string())
        })();
        (revision, result)
    });
}

pub fn is_image(file: &Attachment) -> bool {
    let mime = file.content_type.as_deref().unwrap_or("").split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    ["image/png", "image/jpeg", "image/webp", "image/gif"].contains(&mime.as_str())
        || ["png", "jpg", "jpeg", "webp", "gif"].contains(&file.filename.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str())
}
pub(crate) fn document_type(file:&Attachment)->bool{
    let extension=file.filename.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    ["html","htm","txt","md","json","rs","ts","tsx","js","css","csv","log","yaml","yml","toml","py","sh"].contains(&extension.as_str())
}
pub(crate) fn download(port: u16, path: &str, limit: u64) -> Result<Vec<u8>, String> {
    let config = ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(Duration::from_secs(30))).build();
    let mut response = ureq::Agent::new_with_config(config).get(format!("http://127.0.0.1:{port}{path}")).call().map_err(|e| e.to_string())?;
    if response.status().as_u16() != 200 { return Err("Attachment download did not return file bytes; redirects and empty responses are not accepted.".into()); }
    response.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| e.to_string())
}
pub struct Downloads { pub worker: Latest<Result<String, String>>, pub busy: bool, pub status: Option<String>, pub error: Option<String> }
impl Downloads {
    pub fn new() -> Self { Self { worker: Latest::default(), busy: false, status: None, error: None } }
    pub fn poll(&mut self) -> bool {
        if let Some(result) = self.worker.take() {
            self.busy = false;
            match result { Ok(name) => self.status = Some(format!("Saved {name}")), Err(error) => { self.status = None; self.error = Some(error); } }
            return true;
        } false
    }
}
fn suggested_name(name: &str) -> String {
    let name: String = name.rsplit(['/', '\\']).next().unwrap_or("attachment").chars()
        .filter(|c| !c.is_control() && !"<>:\"|?*".contains(*c)).take(180).collect();
    let name = name.trim_matches([' ', '.']); if name.is_empty() { "attachment".into() } else { name.into() }
}
fn save_new(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    // Never replace an existing file, including when scripted native dialogs
    // bypass the OS overwrite confirmation. Download failure cannot truncate it.
    let mut file = std::fs::OpenOptions::new().create_new(true).write(true).open(path)
        .map_err(|e| format!("Could not create download. Choose a new filename: {e}"))?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    if let Err(error) = result { drop(file); let _ = std::fs::remove_file(path); return Err(format!("Download could not be saved: {error}")); }
    Ok(())
}
fn save(s: &mut State, message: &str, file: &Attachment, tx: &mut Tx) {
    if s.downloads.busy || s.demo || file.size > 50 * 1024 * 1024 { return; }
    let Some(thread) = &s.thread else { return; };
    if ![thread.as_str(), message, file.id.as_str()].iter().all(|id| crate::identity::valid_id(id)) { return; }
    let path = format!("/api/chat/threads/{thread}/messages/{message}/attachments/{}", file.id); let port = s.port;
    s.downloads.busy = true; s.downloads.status = None; s.downloads.error = None;
    let options = rune::FileDialogOptions { title: "Save attachment · up to 50 MiB · choose a new filename".into(), file_name: Some(suggested_name(&file.filename)), add_to_recent: false, ..Default::default() };
    tx.save_file(options, move |s: &mut State, result, _| match result {
        Ok(Some(destination)) => {
            s.downloads.status = Some("Downloading attachment…".into());
            s.downloads.worker.request((port, path, destination), |(port, path, destination)| {
                let bytes = download(port, &path, 50 * 1024 * 1024)?;
                save_new(&destination, &bytes)?;
                Ok(destination.file_name().map_or_else(|| "attachment".into(), |name| name.to_string_lossy().into_owned()))
            });
        }
        Ok(None) => s.downloads.busy = false,
        Err(error) => { s.downloads.busy = false; s.downloads.error = Some(error.to_string()); }
    });
}
#[derive(serde::Deserialize, Default)]
struct PageExcerpt { title: String, excerpt: String }
#[derive(Default)]
struct Thumbnail { image: Option<Image>, error: Option<String>, ready: bool, page: Option<PageExcerpt> }
type Job = (String, String);
pub struct Thumbnails {
    pub worker: Latest<(u64, String, Result<Vec<u8>, String>)>, pub cache: Option<ImageCache>,
    pub(crate) embed_widths: HashMap<String, f32>,
    items: HashMap<String, Thumbnail>, queue: VecDeque<Job>, busy: bool,
}
impl Thumbnails {
    #[cfg(test)]
    pub(crate) fn seed_preview(&mut self, url: &str, w: u32, h: u32) {
        let (done, ready) = std::sync::mpsc::channel();
        let cache = ImageCache::new(std::sync::Arc::new(move || { let _ = done.send(()); }));
        let image = cache.rgba(w, h, vec![255; (w*h*4) as usize]);
        if image.size().is_none() { ready.recv_timeout(Duration::from_secs(5)).expect("fixture image decode"); }
        assert_eq!(image.size(), Some([w, h]));
        self.items.insert(url.into(), Thumbnail { image: Some(image), ready: true, ..Default::default() });
    }
    pub fn new() -> Self { Self { worker: Latest::default(), cache: None, embed_widths: HashMap::new(), items: HashMap::new(), queue: VecDeque::new(), busy: false } }
    pub fn clear(&mut self) { self.items.clear(); self.embed_widths.clear(); self.queue.clear(); self.busy = false; }
    pub fn poll(&mut self, generation: u64, port: u16) -> bool {
        let mut changed = false;
        if let Some((rev, key, result)) = self.worker.take() {
            if rev == generation {
                self.busy = false; changed = true;
                if let Some(item) = self.items.get_mut(&key) {
                    match result {
                        Ok(bytes) if item.page.is_some() => {
                            item.page = serde_json::from_slice(&bytes).ok();
                            item.ready = true;
                        }
                        Ok(bytes) => if let Some(cache) = &self.cache { item.image = Some(cache.load_scaled(bytes, 420.0, 1.0)); },
                        Err(_) => { item.error = Some("Image unavailable. Open the attachment to retry.".into()); item.ready = true; }
                    }
                }
            }
        }
        for item in self.items.values_mut() {
            if !item.ready && item.image.as_ref().is_some_and(|image| image.size().is_some() || image.error().is_some()) {
                item.ready = true; changed = true;
                if item.image.as_ref().is_some_and(|image| image.error().is_some()) { item.error = Some("Image could not be decoded.".into()); }
            }
        }
        if !self.busy && let Some((key, path)) = self.queue.pop_front() {
            self.busy = true;
            self.worker.request((generation, key, port, path), |(generation, key, port, path)| {
                let result = if path.starts_with("https://") {
                    if crate::rich_content::proxy_image(&path) {
                        (|| { let config = ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(Duration::from_secs(30))).build();
                            let mut response = ureq::Agent::new_with_config(config).get(&path).call().map_err(|e| e.to_string())?;
                            response.body_mut().with_config().limit(10 * 1024 * 1024).read_to_vec().map_err(|e| e.to_string()) })()
                    } else { Err("Unsafe preview address".into()) }
                } else { download(port, &path, 10 * 1024 * 1024) };
                (generation, key, result)
            });
        }
        changed
    }
}
/// Return the float height as well as the image so a decoded landscape thumbnail
/// releases its space earlier. Only cached Discord URLs can reach this queue.
pub fn proxy_card(s: &State, key: &str, url: &str, label: &str, thumbnail: bool, ratio: Option<f32>) -> (El, f32) {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let t = s.preferences.theme();
    let item = s.thumbnails.items.get(url);
    let decoded = item.and_then(|i| i.image.as_ref()).filter(|i| i.size().is_some() && i.error().is_none());
    let ratio = ratio.filter(|r| r.is_finite() && *r > 0.0).unwrap_or(if thumbnail { 1.0 } else { 1.6 });
    let height = (80.0 / ratio).min(80.0);
    // Rune also reduces the width of an aspect-ratio box when max-height
    // binds. Measure with an inner spacer so the pixels and hit area stay full width.
    let mut frame = col().key(key).role("img").label(label).w_full().radius(8.0).clip_rounded(8.0);
    if thumbnail { frame = frame.max_w(80.0).h(height); }
    else {
        frame = frame.min_h(140.0).child(el().w_full().aspect_ratio(ratio).max_h(300.0).a11y_hidden());
    }
    let mut image = el().absolute(0.0,0.0).w_full().h_full().center();
    if let Some(pixels) = decoded {
        image = image.pixels_fit(pixels.pixels(), rune::SurfaceFit::Fit);
    } else if item.is_some_and(|i| i.error.is_some()) || (s.thumbnails.items.len() >= 32 && item.is_none()) {
        image = image.fill(t.row).child(text("Image preview unavailable").role("status")
            .font(TextStyle::new(11.0, 400.0)).color(t.muted).w_full().align(rune::Align::Center).wrap_anywhere());
    } else {
        image = image.child(presentation::skeleton(s, label, &format!("{key}-loading")));
    }
    // Refresh the visibility observer on an edited embed without exposing its URL
    // in element keys. The cache itself compares full URLs, never hash values.
    let mut id = DefaultHasher::new();
    url.hash(&mut id);
    let url = url.to_owned(); let generation = s.generation;
    let image = image.key(format!("{key}-visible-{:x}", id.finish()))
        .on_visible(move |s: &mut State, visible, tx| {
            if visible && generation == s.generation && !s.thumbnails.items.contains_key(&url) && s.thumbnails.items.len() < 32 && crate::rich_content::proxy_image(&url) {
                s.thumbnails.items.insert(url.clone(), Thumbnail::default());
                s.thumbnails.queue.push_back((url.clone(), url.clone())); tx.request_poll();
            }
        });
    (frame.child(image), height)
}
fn request_thumbnail(s: &mut State, message: &str, file: &Attachment) {
    let video=video::mode(file).is_some();
    let html = crate::html_preview::is_html(&file.filename) && !video && !is_image(file);
    if (!html && !video && !is_image(file)) || file.size > 10 * 1024 * 1024 || s.thumbnails.items.contains_key(&file.id) || s.thumbnails.items.len() >= 32 { return; }
    let Some(thread) = &s.thread else { return; };
    if ![thread.as_str(), message, file.id.as_str()].iter().all(|id| crate::identity::valid_id(id)) { return; }
    s.thumbnails.items.insert(file.id.clone(), Thumbnail { page: html.then(PageExcerpt::default), ..Default::default() });
    let suffix=if video{"?thumbnail=1"}else if html{"?thumbnail=html"}else{""};
    s.thumbnails.queue.push_back((file.id.clone(), format!("/api/chat/threads/{thread}/messages/{message}/attachments/{}{suffix}", file.id)));
}
pub fn card(s: &State, message: &str, file: &Attachment) -> El {
    presentation::card(s,message,file)
}
pub use presentation::pills::{Pills, poll_pills, staged, pill_overlay};
pub use presentation::pills::outgoing;
pub fn is_image_preview(s:&State)->bool{s.preview.open&&s.preview.image_type}
pub fn is_document_preview(s:&State)->bool{s.preview.open&&!s.preview.image_type&&s.preview.audio_mime.is_none()}
pub(crate) fn preview_icon(name:&str,size:f32,color:rune::Color)->El{presentation::icon(name,size,color)}
pub fn save_preview(s:&mut State,tx:&mut Tx){if let Some((message,file))=s.preview.file.clone(){save(s,&message,&file,tx);}}
pub fn image_dialog(s:&State,viewport:(f32,f32))->Option<El>{(s.preview.open&&s.preview.image_type).then(||presentation::image_dialog(s,viewport))}
fn open_external(s:&mut State,message:&str,file:&Attachment,tx:&mut Tx){
    let Some(thread)=&s.thread else{return;};
    if ![thread.as_str(),message,file.id.as_str()].iter().all(|id|crate::identity::valid_id(id)){return;}
    let url=format!("http://127.0.0.1:{}/api/chat/threads/{thread}/messages/{message}/attachments/{}",s.port,file.id);
    if let Err(error)=tx.open_url_then(&url,|s:&mut State,result,_|{if let Err(error)=result{s.composer.error=Some(error.to_string());}}){s.composer.error=Some(error.to_string());}
}

#[cfg(test)] mod tests {
    #[test] fn preview_copy_acknowledgement_is_revision_guarded_and_reports_failures() {
        let mut preview = super::Preview::new(); preview.open = true; preview.copying = true;
        preview.finish_copy(0, Ok(())); assert_eq!(preview.copy_status.as_deref(), Some("Preview copied")); assert!(!preview.copying);
        preview.finish_copy(0, Err("Clipboard unavailable".into())); assert!(preview.copy_status.as_deref().unwrap().contains("Clipboard unavailable"));
        preview.close(); preview.finish_copy(0, Ok(())); assert!(preview.copy_status.is_none());
    }
    use super::*;
    #[test] fn download_names_cannot_supply_directories_or_windows_metacharacters() {
        assert_eq!(suggested_name("../../notes.txt"), "notes.txt");
        assert_eq!(suggested_name("C:\\private\\notes?.txt"), "notes.txt");
        assert_eq!(suggested_name("..."), "attachment");
    }
    #[test] fn save_never_overwrites_an_existing_file() {
        let path = std::env::temp_dir().join(format!("rune-download-{}", uuid::Uuid::new_v4()));
        save_new(&path, b"existing").unwrap(); assert!(save_new(&path, b"replacement").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"existing"); std::fs::remove_file(path).unwrap();
    }
}
