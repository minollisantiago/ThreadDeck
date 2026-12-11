use crate::{State, client::Attachment};
use rune::{Image, ImageCache, Latest};
use std::time::Duration;

pub struct Preview {
    pub worker: Latest<(u64, Result<Vec<u8>, String>)>, pub cache: Option<ImageCache>,
    pub image: Option<Image>, pub text: Option<String>, pub title: String,
    pub status: String, pub open: bool, revision: u64, image_type: bool,
}
impl Preview {
    pub fn new() -> Self { Self { worker: Latest::default(), cache: None, image: None, text: None,
        title: String::new(), status: String::new(), open: false, revision: 0, image_type: false } }
    pub fn close(&mut self) { self.open = false; self.revision += 1; self.image = None; self.text = None; }
    pub fn poll(&mut self) -> bool {
        let Some((revision, result)) = self.worker.take() else { return false; };
        if revision != self.revision || !self.open { return false; }
        match result {
            Ok(bytes) if self.image_type => {
                if let Some(cache) = &self.cache { self.image = Some(cache.load_scaled(bytes, 800.0, 1.0)); }
                self.status = "Image preview · open attachment for full size".into();
            }
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => { self.text = Some(text.chars().take(32_000).collect()); self.status = "Text preview · up to 32,000 characters".into(); }
                Err(_) => self.status = "Not a UTF-8 text file. Use Open attachment to download.".into(),
            },
            Err(e) => self.status = e,
        }
        true
    }
}

pub fn open(s: &mut State, message: &str, attachment: &Attachment) {
    let Some(thread) = s.thread.clone() else { return; };
    if s.demo || ![thread.as_str(), message, attachment.id.as_str()].iter().all(|id|
        (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())) { return; }
    s.preview.close(); s.preview.open = true; s.preview.title = attachment.filename.clone();
    let extension = attachment.filename.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    s.preview.image_type = ["png", "jpg", "jpeg", "webp", "gif"].contains(&extension.as_str());
    let text = ["txt", "md", "json", "rs", "ts", "tsx", "js", "css", "html", "csv", "log", "yaml", "yml", "toml", "py", "sh"].contains(&extension.as_str());
    let limit = if s.preview.image_type { 10 * 1024 * 1024 } else { 128 * 1024 };
    if (!text && !s.preview.image_type) || attachment.size > limit as u64 {
        s.preview.status = "Preview unavailable for this type/size. Use Open attachment to download.".into(); return;
    }
    s.preview.status = "Loading attachment…".into();
    let path = format!("/api/chat/threads/{thread}/messages/{message}/attachments/{}", attachment.id);
    s.preview.worker.request((s.port, path, s.preview.revision, limit), |(port, path, revision, limit)| {
        let result = (|| {
            let config = ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(Duration::from_secs(30))).build();
            let mut response = ureq::Agent::new_with_config(config).get(format!("http://127.0.0.1:{port}{path}"))
                .call().map_err(|e| e.to_string())?;
            response.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| e.to_string())
        })();
        (revision, result)
    });
}
