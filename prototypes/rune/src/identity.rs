use crate::{State, client};
use rune::{Image, ImageCache, Latest, TextEdit};
use serde::Deserialize;
use std::time::Duration;

pub fn initialize_tls() {
    // Explicit for ureq's provider-free feature. Ring keeps the existing GNU
    // cross-build portable; only public CDN avatars use HTTPS in this client.
    #[allow(deprecated)] // Ring is not PQ-capable; certificate verification stays enabled.
    let provider = rustls::crypto::ring::default_provider();
    let _ = provider.install_default();
}

#[derive(Deserialize)]
pub struct Profile {
    pub id: String, pub username: String,
    #[serde(rename = "displayName")] pub display_name: String,
    #[serde(rename = "avatarUrl")] pub avatar_url: Option<String>,
}
#[derive(Deserialize)]
pub struct Response { pub profile: Option<Profile> }
pub struct Identity {
    pub profile: Option<Profile>, pub input: TextEdit, pub error: Option<String>, pub loading: bool,
    pub worker: Latest<(u64, Result<Response, String>)>,
    pub avatar_worker: Latest<(u64, Result<Vec<u8>, String>)>,
    pub cache: Option<ImageCache>, pub avatar: Option<Image>, revision: u64, avatar_ready: bool,
}
impl Identity {
    pub fn new() -> Self {
        Self { profile: None, input: TextEdit::new(""), error: None, loading: false,
            worker: Latest::default(), avatar_worker: Latest::default(), cache: None, avatar: None, revision: 0, avatar_ready: false }
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some((revision, result)) = self.worker.take() {
            if revision == self.revision {
                self.loading = false; changed = true;
                match result {
                    Ok(response) => {
                        self.profile = response.profile; self.avatar = None; self.avatar_ready = false; self.error = None;
                        if let Some(profile) = &self.profile {
                            if self.input.text.is_empty() { self.input = TextEdit::new(profile.id.clone()); }
                            if let Some(url) = profile.avatar_url.as_deref().filter(|url| valid_avatar(url)) {
                                self.avatar_worker.request((revision, url.to_owned()), |(revision, url)| {
                                    let result = (|| {
                                        let config = ureq::Agent::config_builder().max_redirects(0)
                                            .timeout_global(Some(Duration::from_secs(15))).build();
                                        let mut response = ureq::Agent::new_with_config(config).get(url).call().map_err(|e| e.to_string())?;
                                        response.body_mut().with_config().limit(1024 * 1024).read_to_vec().map_err(|e| e.to_string())
                                    })();
                                    (revision, result)
                                });
                            }
                        }
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
        if let Some((revision, result)) = self.avatar_worker.take() {
            if revision == self.revision {
                changed = true;
                match result {
                    Ok(bytes) => if let Some(cache) = &self.cache { self.avatar = Some(cache.load_scaled(bytes, 96.0, 1.0)); },
                    Err(_) => self.error = Some("Avatar unavailable; showing initials. Refresh to retry.".into()),
                }
            }
        }
        if !self.avatar_ready && self.avatar.as_ref().is_some_and(|image| image.size().is_some() || image.error().is_some()) {
            self.avatar_ready = true; changed = true;
            if self.avatar.as_ref().is_some_and(|image| image.error().is_some()) { self.error = Some("Avatar could not be decoded; showing initials.".into()); }
        }
        changed
    }
}
pub fn valid_avatar(value: &str) -> bool {
    let Ok(url) = url::Url::parse(value) else { return false; };
    if url.scheme() != "https" || url.host_str() != Some("cdn.discordapp.com") || !url.username().is_empty()
        || url.password().is_some() || url.port().is_some() { return false; }
    let parts: Vec<_> = url.path().trim_start_matches('/').split('/').collect();
    if let ["avatars", id, file] = parts.as_slice() {
        let Some((hash, extension)) = file.rsplit_once('.') else { return false; };
        valid_id(id) && !hash.is_empty() && hash.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            && ["png", "webp", "gif"].contains(&extension)
    } else if let ["embed", "avatars", file] = parts.as_slice() {
        file.strip_suffix(".png").is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
    } else { false }
}
pub fn valid_id(id: &str) -> bool { (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit()) }
pub fn request(s: &mut State, selection: String) {
    if s.demo { return; }
    if !selection.is_empty() && selection != "local" && !valid_id(&selection) {
        s.identity.error = Some("Enter a Discord user ID (17–20 digits).".into()); return;
    }
    s.identity.revision += 1; s.identity.error = None;
    if s.preferences.profile != selection { s.preferences.profile = selection.clone(); s.save_preferences(); }
    if selection == "local" {
        s.identity.loading = false; s.identity.profile = None; s.identity.avatar = None; return;
    }
    s.identity.loading = true;
    let path = if selection.is_empty() { "/api/chat/profile".into() } else { format!("/api/chat/profile?userId={selection}") };
    s.identity.worker.request((s.port, path, s.identity.revision), |(port, path, revision)| {
        (revision, client::get(port, &path).and_then(|value| serde_json::from_value(value).map_err(|e| e.to_string())))
    });
}
pub fn connect(s: &mut State) {
    let id = s.identity.input.text.trim().to_owned();
    if !valid_id(&id) { s.identity.error = Some("Enter a Discord user ID (17–20 digits).".into()); return; }
    request(s, id);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn tls_provider_is_installed_before_avatar_requests() {
        initialize_tls();
        assert!(rustls::crypto::CryptoProvider::get_default().is_some());
    }
    #[test] fn avatar_requests_are_cdn_only() {
        assert!(valid_avatar("https://cdn.discordapp.com/avatars/219193146045628418/abc_123.png?size=128"));
        assert!(valid_avatar("https://cdn.discordapp.com/embed/avatars/0.png"));
        for url in ["http://cdn.discordapp.com/embed/avatars/0.png", "https://evil.test/embed/avatars/0.png",
            "https://cdn.discordapp.com.evil.test/embed/avatars/0.png", "https://user@cdn.discordapp.com/embed/avatars/0.png", "https://cdn.discordapp.com/api/other"] { assert!(!valid_avatar(url)); }
    }
}
