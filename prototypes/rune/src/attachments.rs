use crate::{State, client::Attachment};
use rune::{Image, ImageCache, Latest, El, TextStyle, Tx, col, el, row, text};
use std::collections::{HashMap, VecDeque};
use std::time::Duration;

pub struct Preview {
    pub worker: Latest<(u64, Result<Vec<u8>, String>)>, pub cache: Option<ImageCache>,
    pub image: Option<Image>, pub text: Option<String>, pub title: String,
    pub status: String, pub open: bool, revision: u64, image_type: bool,
    pub opener: String,
    pub lines: Vec<String>, pub copy_status: Option<String>, pub copying: bool,
    pub html: Option<String>, pub renderer: Option<crate::html_preview::Renderer>, html_type: bool,
    pub audio: Option<Vec<u8>>, pub player: Option<crate::audio_playback::Player>, audio_mime: Option<&'static str>, waveform: Option<String>,
}
impl Preview {
    pub fn new() -> Self { Self { worker: Latest::default(), cache: None, image: None, text: None,
        title: String::new(), status: String::new(), open: false, revision: 0, image_type: false, opener: String::new(), lines: vec![], copy_status: None, copying: false, html: None, renderer: None, html_type: false, audio: None, player: None, audio_mime: None, waveform: None } }
    pub fn close(&mut self) { self.open = false; self.revision += 1; self.image = None; self.text = None; self.lines.clear(); self.copy_status = None; self.copying = false; self.html = None; self.renderer = None; self.audio = None; self.player = None; self.audio_mime = None; self.waveform = None; }
    fn finish_copy(&mut self, revision: u64, result: Result<(), String>) {
        if self.open && self.revision == revision {
            self.copying = false; self.copy_status = Some(match result { Ok(()) => "Preview copied".into(), Err(error) => format!("Could not copy preview: {error}. Try again.") });
        }
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some(result) = self.player.as_mut().and_then(|player| player.poll()) {
            changed = true;
            self.status = match result {
                crate::audio_playback::Event::Ready => "Audio player ready in a separate window · press Play there · closing this preview stops playback".into(),
                crate::audio_playback::Event::Closed => { self.player = None; "Audio player closed · reopen to play again".into() },
                crate::audio_playback::Event::Failed(error) => { self.player = None; error },
            };
        }
        if let Some(result) = self.renderer.as_mut().and_then(|renderer| renderer.poll()) {
            changed = true;
            self.status = match result {
                crate::html_preview::Event::Ready => "Isolated static HTML loaded in a separate window · no scripts or network · close this preview to close that window".into(),
                crate::html_preview::Event::Closed => { self.renderer = None; "Isolated preview closed · source remains available".into() },
                crate::html_preview::Event::Failed(error) => { self.renderer = None; error },
            };
        }
        let Some((revision, result)) = self.worker.take() else { return changed; };
        if revision != self.revision || !self.open { return false; }
        match result {
            Ok(bytes) if self.audio_mime.is_some() => { self.audio = Some(bytes); self.status = "Audio ready · open the player, then explicitly press Play · playback never transcribes or sends".into(); }
            Ok(bytes) if self.image_type => {
                if let Some(cache) = &self.cache { self.image = Some(cache.load_scaled(bytes, 800.0, 1.0)); }
                self.status = "Image preview · open attachment for full size".into();
            }
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => {
                    if self.html_type { self.html = Some(text.clone()); }
                    let count = text.chars().count(); let shown: String = text.chars().take(32_000).collect();
                    self.lines = shown.split('\n').map(|line| line.trim_end_matches('\r').to_owned()).collect();
                    self.status = if count > 32_000 { format!("Text preview · first 32,000 of {count} characters · Copy copies only this preview") }
                        else { format!("Text preview · {} lines", self.lines.len()) }; self.text = Some(shown);
                }
                Err(_) => self.status = "Not a UTF-8 text file. Use Open attachment to download.".into(),
            },
            Err(e) => self.status = e,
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

pub fn render_html(s: &mut State, _: &mut Tx) {
    if s.preview.renderer.is_some() { return; }
    let Some(html) = s.preview.html.clone() else { return; };
    match crate::html_preview::launch(html) {
        Ok(renderer) => { s.preview.renderer = Some(renderer); s.preview.status = "Opening separate isolated static HTML window · scripts, network, forms and downloads blocked. Close this preview to close that window.".into(); }
        Err(error) => s.preview.status = error,
    }
}

pub fn play_audio(s: &mut State, _: &mut Tx) {
    if s.preview.player.is_some() { return; }
    let (Some(bytes), Some(mime)) = (s.preview.audio.clone(), s.preview.audio_mime) else { return; };
    match crate::audio_playback::launch(bytes, mime, s.preferences.mode == crate::appearance::Mode::Light, s.preview.waveform.clone()) {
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
    let extension = attachment.filename.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    s.preview.image_type = is_image(attachment);
    s.preview.html_type = crate::html_preview::is_html(&attachment.filename);
    s.preview.audio_mime = crate::audio_playback::mime(&attachment.filename, attachment.content_type.as_deref());
    s.preview.waveform = attachment.waveform.clone();
    let text = s.preview.html_type || ["txt", "md", "json", "rs", "ts", "tsx", "js", "css", "csv", "log", "yaml", "yml", "toml", "py", "sh"].contains(&extension.as_str());
    let limit = if s.preview.audio_mime.is_some() { crate::audio_playback::LIMIT } else if s.preview.image_type || s.preview.html_type { crate::html_preview::LIMIT } else { 128 * 1024 };
    if (!text && !s.preview.image_type && s.preview.audio_mime.is_none()) || attachment.size > limit as u64 {
        s.preview.status = "Preview unavailable for this type/size. Use Open attachment to download.".into(); return;
    }
    s.preview.status = "Loading attachment…".into();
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
struct Thumbnail { image: Option<Image>, error: Option<String>, ready: bool }
type Job = (String, String);
pub struct Thumbnails {
    pub worker: Latest<(u64, String, Result<Vec<u8>, String>)>, pub cache: Option<ImageCache>,
    items: HashMap<String, Thumbnail>, queue: VecDeque<Job>, busy: bool,
}
impl Thumbnails {
    pub fn new() -> Self { Self { worker: Latest::default(), cache: None, items: HashMap::new(), queue: VecDeque::new(), busy: false } }
    pub fn clear(&mut self) { self.items.clear(); self.queue.clear(); self.busy = false; }
    pub fn poll(&mut self, generation: u64, port: u16) -> bool {
        let mut changed = false;
        if let Some((rev, key, result)) = self.worker.take() {
            if rev == generation {
                self.busy = false; changed = true;
                if let Some(item) = self.items.get_mut(&key) {
                    match result {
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
pub fn proxy_card(s: &State, key: &str, url: &str, label: &str, thumbnail: bool) -> El {
    let t = s.preferences.theme(); let item = s.thumbnails.items.get(key); let key = key.to_owned(); let label = label.to_owned();
    let mut image = el().key(key.clone()).role("image").label(label.clone()).w_full().max_w(if thumbnail { 80.0 } else { 400.0 }).h(if thumbnail { 80.0 } else { 200.0 }).radius(8.0).clip_rounded(8.0).center().fill(t.row);
    if let Some(pixels) = item.and_then(|i| i.image.as_ref()).filter(|i| i.size().is_some() && i.error().is_none()) { image = image.pixels_fit(pixels.pixels(), rune::SurfaceFit::Fit); }
    else { image = image.child(text(item.and_then(|i| i.error.as_deref()).unwrap_or(if s.thumbnails.items.len() >= 32 && item.is_none() { "Preview cache full" } else { "Loading cached preview…" })).font(TextStyle::new(10.0, 400.0)).color(t.subtle).wrap().padding(8.0)); }
    let url = url.to_owned(); let generation = s.generation;
    image.on_visible(move |s: &mut State, visible, tx| {
        if visible && generation == s.generation && !s.thumbnails.items.contains_key(&key) && s.thumbnails.items.len() < 32 && crate::rich_content::proxy_image(&url) {
            s.thumbnails.items.insert(key.clone(), Thumbnail { image: None, error: None, ready: false });
            s.thumbnails.queue.push_back((key.clone(), url.clone())); tx.request_poll();
        }
    })
}
fn request_thumbnail(s: &mut State, message: &str, file: &Attachment) {
    if !is_image(file) || file.size > 10 * 1024 * 1024 || s.thumbnails.items.contains_key(&file.id) || s.thumbnails.items.len() >= 32 { return; }
    let Some(thread) = &s.thread else { return; };
    if ![thread.as_str(), message, file.id.as_str()].iter().all(|id| crate::identity::valid_id(id)) { return; }
    s.thumbnails.items.insert(file.id.clone(), Thumbnail { image: None, error: None, ready: false });
    s.thumbnails.queue.push_back((file.id.clone(), format!("/api/chat/threads/{thread}/messages/{message}/attachments/{}", file.id)));
}
pub fn card(s: &State, message: &str, file: &Attachment) -> El {
    let t = s.preferences.theme(); let image = is_image(file);
    let mut card = col().key(format!("attachment-card-{}", file.id)).w_full().max_w(if image { 420.0 } else { 320.0 })
        .my(9.0).radius(15.0).clip_rounded(15.0).fill(t.surface).border(1.0, t.rule);
    if image {
        let thumb = s.thumbnails.items.get(&file.id);
        let mut picture = el().key(format!("preview-{}", file.id)).role("button").label(format!("Enlarge {}", file.filename)).focusable(true)
            .w_full().h(180.0).center().fill(t.ground).focus_ring(2.0, -2.0, t.ink);
        if let Some(pixels) = thumb.and_then(|thumb| thumb.image.as_ref()).filter(|image| image.size().is_some() && image.error().is_none()) {
            picture = picture.child(el().key(format!("inline-image-{}", file.id)).role("image").label(file.filename.clone()).w_full().h_full().pixels_fit(pixels.pixels(), rune::SurfaceFit::Fit));
        } else {
            let label = thumb.and_then(|thumb| thumb.error.as_deref()).unwrap_or(if file.size > 10 * 1024 * 1024 { "Preview exceeds 10 MiB" } else if s.thumbnails.items.len() >= 32 && thumb.is_none() { "Open image to preview" } else { "Loading image…" });
            picture = picture.child(text(label).font(TextStyle::new(11.0, 400.0)).color(t.subtle).wrap().padding(12.0));
        }
        let id = message.to_owned(); let attachment = file.clone();
        picture = picture.on_press(move |s: &mut State, _: &mut Tx| open(s, &id, &attachment));
        let id = message.to_owned(); let attachment = file.clone();
        card = card.child(picture.on_visible(move |s: &mut State, visible, tx| { if visible { request_thumbnail(s, &id, &attachment); tx.request_poll(); } }));
    }
    let mut details = col().padding(if image { 12.0 } else { 18.0 }).gap(10.0).w_full()
        .child(text(file.filename.clone()).font(TextStyle::new(12.0, 500.0)).color(t.text).w_full().wrap())
        .child(text(format!("{} bytes", file.size)).font(TextStyle::new(11.0, 400.0)).color(t.subtle));
    let mut actions = row().w_full().gap(12.0);
    if !image {
        let id = message.to_owned(); let attachment = file.clone();
        actions = actions.child(link_button(s, format!("preview-{}", file.id), if crate::audio_playback::mime(&file.filename, file.content_type.as_deref()).is_some() { "Preview audio" } else { "Preview file" }, move |s, _| open(s, &id, &attachment)));
        if s.controls.supports("audio-prompt") && crate::audio_playback::mime(&file.filename, file.content_type.as_deref()).is_some() {
            let id = message.to_owned(); let attachment = file.clone();
            actions = actions.child(link_button(s, format!("forward-audio-{}", file.id), "Use as prompt", move |s, _| crate::composer::forward_audio(s, &id, &attachment))
                .disabled(!crate::composer::can_forward_audio(s, message, file))
                .help("Uploads this published recording as your draft's one audio prompt (up to 10 MiB). Only explicit Send/Queue transcribes and publishes it."));
        }
    }
    if let Some(thread) = &s.thread {
        if [thread.as_str(), message, file.id.as_str()].iter().all(|id| crate::identity::valid_id(id)) {
            let url = format!("http://127.0.0.1:{}/api/chat/threads/{thread}/messages/{message}/attachments/{}", s.port, file.id);
            actions = actions.child(link_button(s, format!("attachment-{}", file.id), "Open attachment", move |s, tx| {
                if let Err(e) = tx.open_url_then(&url, |s: &mut State, result, _| { if let Err(e) = result { s.composer.error = Some(e.to_string()); } }) { s.composer.error = Some(e.to_string()); }
            }));
            let id = message.to_owned(); let file = file.clone(); let too_large = file.size > 50 * 1024 * 1024;
            actions = actions.child(link_button(s, format!("download-{}", file.id), "Download", move |s, tx| save(s, &id, &file, tx))
                .help(if too_large { "Native downloads support files up to 50 MiB. Use Open attachment for larger files." } else { "Save attachment to a new file on your device" }).disabled(s.downloads.busy || too_large));
        }
    }
    details = details.child(actions); card.child(details)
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
fn link_button(s: &State, key: String, label: &str, action: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let t = s.preferences.theme();
    el().key(key).role("button").label(label).focusable(true).min_h(28.0).px(4.0).radius(6.0).center().hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
        .child(text(label).font(TextStyle::new(11.0, 400.0)).color(t.ink)).on_press(action)
}
