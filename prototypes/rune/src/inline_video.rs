//! One on-demand player per conversation. Only bounded bytes cross into WebView2.
use super::{Attachment, State};
use crate::{html_policy::Mode, html_preview::{self, BrowserKey, Event, Renderer}};
use rune::{El, Tx, el, text};
use std::time::Duration;

pub(super) fn mode(file: &Attachment) -> Option<Mode> {
    let mime = file.content_type.as_deref().unwrap_or_default().split(';').next()?.trim();
    match mime.to_ascii_lowercase().as_str() {
        "video/mp4" | "video/x-m4v" => Some(Mode::Mp4),
        "video/webm" => Some(Mode::Webm),
        "" | "application/octet-stream" => match file.filename.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "mp4" | "m4v" => Some(Mode::Mp4),
            // An untyped WebM without dimensions may be an audio prompt.
            "webm" if file.width.unwrap_or(0)>0 && file.height.unwrap_or(0)>0 => Some(Mode::Webm),
            _ => None,
        },
        _ => None,
    }
}

enum Phase {
    Downloading,
    Pending(Vec<u8>),
    Playing(Renderer, bool),
    Failed,
}

pub(super) struct Player {
    message: String,
    id: String,
    mode: Mode,
    slot: rune::NativeView,
    phase: Phase,
}

impl Player {
    pub(super) fn matches(&self, message: &str, file: &Attachment) -> bool {
        self.message == message && self.id == file.id
    }

    pub(super) fn loaded(&mut self, result: Result<Vec<u8>,String>) {
        self.phase = match result {
            Ok(bytes) if !bytes.is_empty() && bytes.len() <= html_preview::LIMIT => Phase::Pending(bytes),
            _ => Phase::Failed,
        };
    }

    pub(super) fn view(&self, s: &State, name: &str) -> El {
        let theme = s.preferences.theme();
        if matches!(self.phase, Phase::Failed) {
            return text("Video unavailable. Close and retry or download the file.").role("status").color(theme.muted).wrap();
        }
        let host = el().key(format!("video-host-{}",self.id)).role("webview").label(format!("Video: {name}"))
            .w_full().h_full().focusable(true).focus_ring(2.0,-2.0,theme.ink)
            .native_view(&self.slot).frame_motion(rune::Anim::INSTANT)
            .on_layout_tx(|_:&mut State,_,tx|tx.request_poll())
            .on_focus_change(|s:&mut State, focused, _| {
                if focused && let Some(Player{phase:Phase::Playing(renderer,_),..})=&s.preview.video {
                    renderer.focus(false);
                }
            });
        el().w_full().aspect_ratio(16.0/9.0).max_h(440.0).fill(theme.surface).center()
            .child(if matches!(self.phase,Phase::Playing(_,true)){el()}else{text("Loading video…").role("status").color(theme.muted)})
            .child(host.absolute(0.0,0.0))
    }
}

pub(super) fn toggle(s:&mut State, message:&str, file:&Attachment, kind:Mode, tx:&mut Tx) {
    if s.preview.video.as_ref().is_some_and(|p|p.matches(message,file)) {
        s.preview.close();
        tx.focus(format!("play-video-{}",file.id),true);
        return;
    }
    let Some(thread)=&s.thread else{return;};
    if s.demo || s.replay_mode || crate::audio_recording::capturing(s) || file.size>html_preview::LIMIT as u64
        || ![thread.as_str(),message,&file.id].iter().all(|id|crate::identity::valid_id(id)){return;}
    let path=format!("/api/chat/threads/{thread}/messages/{message}/attachments/{}",file.id);
    s.inline_audio.stop();
    s.preview.close();
    s.preview.video=Some(Player{message:message.into(),id:file.id.clone(),mode:kind,slot:rune::NativeView::new(),phase:Phase::Downloading});
    s.preview.worker.request((s.port,path,s.preview.revision),|(port,path,revision)|{
        (revision,super::download(port,&path,html_preview::LIMIT as u64))
    });
}

pub(super) fn poll(s:&mut State, tx:&mut Tx)->bool {
    let Some(player)=&s.preview.video else{return false;};
    if !s.conversation_visible() || s.composer.expanded || !s.inline_audio.key.is_empty() || crate::audio_recording::capturing(s)
        || !s.messages.iter().any(|m|m.id==player.message && m.attachments.iter().any(|f|f.id==player.id)) {
        s.preview.close();
        return true;
    }
    let player=s.preview.video.as_mut().unwrap();
    match &mut player.phase {
        Phase::Pending(bytes) if player.slot.in_window() => {
            player.phase=match html_preview::launch_embedded(std::mem::take(bytes),"Video",player.mode,s.port,&player.slot,s.desktop_waker.clone(),s.preferences.palette.css()) {
                Ok(renderer)=>Phase::Playing(renderer,false),
                Err(_)=>Phase::Failed,
            };
            true
        }
        Phase::Playing(renderer,ready)=>{
            match renderer.poll() {
                Some(Event::Closed | Event::Failed(_))=>player.phase=Phase::Failed,
                Some(Event::Key(key))=>{
                    let id=player.id.clone();
                    if matches!(key,BrowserKey::Escape){s.preview.close();}
                    tx.focus(if matches!(key,BrowserKey::Previous){format!("download-{id}")}else{format!("play-video-{id}")},true);
                }
                Some(Event::Ready)=>*ready=true,
                None=>{tx.wake_after(Duration::from_millis(500));return false;}
            }
            true
        }
        _=>false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn video_metadata_respects_audio_and_active_content() {
        let mut file: Attachment=serde_json::from_value(json!({"id":"100000000000000501","filename":"Relay.MP4","size":0})).unwrap();
        assert_eq!(mode(&file),Some(Mode::Mp4));
        for kind in ["text/html","audio/mp4","video/unknown"] {
            file.content_type=Some(kind.into());
            assert_eq!(mode(&file),None);
        }
        file.filename="recording.webm".into();
        file.content_type=Some("application/octet-stream".into());
        assert_eq!(mode(&file),None);
        file.width=Some(640);file.height=Some(480);
        assert_eq!(mode(&file),Some(Mode::Webm));
        file.content_type=Some("audio/webm".into());
        assert_eq!(mode(&file),None);
    }

    #[test]
    fn video_card_only_offers_inline_play_within_limit() {
        for size in [0,html_preview::LIMIT,html_preview::LIMIT+1] {
            let file: Attachment=serde_json::from_value(json!({"id":"100000000000000501","filename":"clip.webm","content_type":"video/webm; codecs=vp9","size":size})).unwrap();
            let mut s=crate::initial();s.demo=true;
            s.preview.file=Some(("100000000000000099".into(),file));
            let mut rt=rune::Runtime::new(s,|s,_|super::super::card(s,"100000000000000099",&s.preview.file.as_ref().unwrap().1),(800.0,120.0),rune::Env::new(true,1.0));
            rt.frame(0.0);
            assert_eq!(rt.find("play-video-100000000000000501").is_some(),size<=html_preview::LIMIT);
            assert!(rt.find("download-100000000000000501").is_some());
            assert!(rt.state.preview.video.is_none());
        }
    }
}
