//! Keep the companion result private and bound to the originating draft until Send.
use crate::{State, composer::File};
use std::{path::PathBuf, sync::mpsc, time::Duration};

#[derive(serde::Deserialize)]
struct Image {
    name: String,
    data: String,
}
#[derive(serde::Deserialize)]
struct ResultData {
    v: u8,
    text: String,
    files: Vec<Image>,
}
enum Event {
    Reviewed(Result<Option<ResultData>, String>),
    Uploaded {
        completed: Vec<(String, File)>,
        status: Result<(), String>,
        text: String,
        files: Vec<File>,
        delivery: String,
    },
}
#[derive(Default)]
pub struct Session {
    pub key: String,
    pub failed_draft: Option<String>,
    events: Option<mpsc::Receiver<Event>>,
    _lifeline: Option<mpsc::Sender<()>>,
}
impl Session {
    pub fn active(&self) -> bool {
        self.events.is_some()
    }
    pub fn blocks(&self, key: &str) -> bool {
        self.key == key && self.active()
    }
}
fn root() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("ThreadDeck");
    let dir = std::fs::read_to_string(base.join("recorder-runtime.txt")).ok()?;
    let dir = dir.trim();
    if !dir.starts_with("electron-") || dir.contains(['/', '\\', ':']) {
        return None;
    }
    let root = base.join(dir);
    (root.join("recorder/rune.cjs").is_file() && root.join("electron.exe").is_file())
        .then_some(root)
}
pub fn available() -> bool {
    root().is_some()
}
pub fn enabled(s: &State) -> bool {
    s.conversation_visible()
        && !s.voice_call.active()
        && !s.composer.recording.pending()
        && s.composer.screen.key.is_empty()
        && crate::composer::can_attach(s)
        && s.draft_key().is_some_and(|k| !s.composer.blocked(k))
}
pub fn start(s: &mut State, tx: &mut rune::Tx) {
    if !enabled(s) {
        return;
    }
    let Some(root) = root() else { return };
    let Some(key) = s.draft_key().cloned() else {
        return;
    };
    let slots = 10usize.saturating_sub(s.composer.drafts.get(&key).map_or(0, |d| d.files.len()));
    let options = serde_json::json!({"v":1,"slots":slots,"accent":s.preferences.palette.css()});
    match launch(root, key.clone(), options) {
        Ok(session) => {
            s.composer.screen = session;
            s.composer.error = None;
            tx.wake_after(Duration::from_millis(100));
        }
        Err(_) => s.composer.screen.failed_draft = Some(key),
    }
}
fn launch(root: PathBuf, key: String, options: serde_json::Value) -> std::io::Result<Session> {
    use std::{
        io::{Read, Write},
        process::{Command, Stdio},
    };
    // Windows GUI Electron does not reliably inherit stdio. Only the child
    // holding the one-use launch token can return a reviewed prompt.
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
    listener.set_nonblocking(true)?;
    let token = uuid::Uuid::new_v4().to_string();
    let mut command = Command::new(root.join("electron.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .arg(root.join("recorder/rune.cjs"))
        .current_dir(root)
        .env(
            "TD_RECORDER_PORT",
            listener.local_addr()?.port().to_string(),
        )
        .env("TD_RECORDER_TOKEN", &token)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let (input, lifetime) = mpsc::channel();
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| -> std::io::Result<Option<ResultData>> {
            let deadline = std::time::Instant::now() + Duration::from_secs(20);
            let mut socket = loop {
                if child.try_wait()?.is_some()
                    || std::time::Instant::now() >= deadline
                    || lifetime
                        .try_recv()
                        .is_err_and(|e| e == mpsc::TryRecvError::Disconnected)
                {
                    return Err(std::io::Error::other("Recorder unavailable"));
                }
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream.set_read_timeout(Some(Duration::from_secs(1)))?;
                        let mut auth = [0u8; 36];
                        if stream.read_exact(&mut auth).is_ok() && auth == token.as_bytes() {
                            break stream;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(50))
                    }
                    Err(e) => return Err(e),
                }
            };
            drop(listener);
            writeln!(socket, "{options}")?;
            let mut bytes = Vec::new();
            let mut buf = [0; 16384];
            while !matches!(lifetime.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
                match socket.read(&mut buf) {
                    Ok(0) => return Ok(serde_json::from_slice(&bytes)?),
                    Ok(n) if bytes.len() + n <= 32 * 1024 * 1024 => {
                        bytes.extend_from_slice(&buf[..n])
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                    {
                        continue;
                    }
                    _ => break,
                }
            }
            Err(std::io::Error::other("Recorder disconnected"))
        })()
        .map_err(|_| "Screen recorder stopped".to_string())
        .and_then(|data| {
            if data
                .as_ref()
                .is_some_and(|r| r.v != 1 || r.text.is_empty() || r.files.len() > 8)
            {
                Err("Invalid screen recording".into())
            } else {
                Ok(data)
            }
        });
        if result.is_err() {
            let _ = child.kill();
        }
        let _ = send.send(Event::Reviewed(result));
        let _ = child.wait();
    });
    Ok(Session {
        key,
        events: Some(receive),
        _lifeline: Some(input),
        ..Default::default()
    })
}
pub fn local(id: &str) -> bool {
    id.starts_with("local-screen:")
}

fn stage(
    composer: &mut crate::composer::Composer,
    key: &str,
    result: ResultData,
) -> Result<(), String> {
    let draft = composer.drafts.entry(key.into()).or_default();
    if draft.files.len() + result.files.len() > 10 {
        return Err("Attach at most 10 files.".into());
    }
    let mut images = Vec::new();
    for image in result.files {
        use base64::prelude::*;
        let bytes = BASE64_STANDARD
            .decode(image.data)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 10485760
            || !bytes.starts_with(&[255, 216])
            || !image.name.starts_with("screen-")
            || !image.name.ends_with("ms.jpg")
            || image.name.contains(['/', '\\'])
        {
            return Err("Invalid screenshot".into());
        }
        images.push((image.name, bytes));
    }
    let mut text = draft.text.text.clone();
    draft.before_screen.get_or_insert_with(|| text.clone());
    if !text.is_empty() {
        text.push_str("\n\n");
    }
    text.push_str(&result.text);
    draft.text = rune::TextEdit::new(text);
    for (name, bytes) in images {
        let id = format!("local-screen:{}", uuid::Uuid::new_v4());
        let size = Some(bytes.len() as u64);
        composer.pills.load(&id, bytes.clone());
        composer.pills.screenshots.insert(id.clone(), bytes.into());
        draft.files.push(File {
            id,
            name,
            available: true,
            audio_prompt: false,
            size,
        });
    }
    Ok(())
}

fn upload(port: u16, name: &str, bytes: &[u8]) -> Result<File, String> {
    let result =
        crate::upload_refs::upload(|owner| crate::client::upload_bytes(port, name, bytes, owner))?;
    let mut file: File = serde_json::from_value(result).map_err(|e| e.to_string())?;
    if !file.available || file.name != name || uuid::Uuid::parse_str(&file.id).is_err() {
        return Err("Invalid screenshot receipt".into());
    }
    file.size = Some(bytes.len() as u64);
    file.audio_prompt = false;
    Ok(file)
}
pub fn prepare(s: &mut State, tx: &mut rune::Tx, key: &str, delivery: &str) -> bool {
    let draft = &s.composer.drafts[key];
    if !draft.files.iter().any(|f| local(&f.id)) {
        return false;
    }
    if s.composer.screen.active() || draft.text.text.trim_start().starts_with('/') {
        s.composer.error =
            Some("Finish recording and send screenshots separately from commands.".into());
        return true;
    }
    let files = draft.files.clone();
    let text = draft.text.text.clone();
    let mut pending = Vec::new();
    for file in files.iter().filter(|f| local(&f.id)) {
        let Some(bytes) = s.composer.pills.screenshots.get(&file.id) else {
            s.composer.error = Some("Reattach the missing screenshot.".into());
            return true;
        };
        pending.push((file.id.clone(), file.name.clone(), bytes.clone()));
    }
    let (send, receive) = mpsc::channel();
    s.composer.screen = Session {
        key: key.into(),
        events: Some(receive),
        ..Default::default()
    };
    let port = s.port;
    let delivery = delivery.to_string();
    std::thread::spawn(move || {
        let mut completed = Vec::new();
        let status = pending.into_iter().try_for_each(|(id, name, bytes)| {
            completed.push((id, upload(port, &name, &bytes)?));
            Ok(())
        });
        let _ = send.send(Event::Uploaded {
            completed,
            status,
            text,
            files,
            delivery,
        });
    });
    tx.wake_after(Duration::from_millis(100));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_merges_into_the_original_editor_with_audio_and_local_images() {
        let mut composer = crate::composer::Composer::new(true);
        let draft = composer.drafts.entry("a".into()).or_default();
        draft.text = rune::TextEdit::new("Fix café");
        draft.files.push(File {
            id: uuid::Uuid::new_v4().to_string(),
            name: "voice.ogg".into(),
            audio_prompt: true,
            available: true,
            size: None,
        });
        let result = |data: &str| ResultData {
            v: 1,
            text: "Screen recording\n[00:01.200] Hover".into(),
            files: vec![Image {
                name: "screen-01-001200ms.jpg".into(),
                data: data.into(),
            }],
        };
        assert!(stage(&mut composer, "a", result("bad")).is_err());
        assert_eq!(composer.drafts["a"].text.text, "Fix café");
        stage(&mut composer, "a", result("/9j/2Q==")).unwrap();
        let draft = &composer.drafts["a"];
        assert_eq!(
            draft.text.text,
            "Fix café\n\nScreen recording\n[00:01.200] Hover"
        );
        assert_eq!(draft.files.len(), 2);
        assert!(draft.files[0].audio_prompt);
        assert!(composer.pills.screenshots.contains_key(&draft.files[1].id));
        assert!(crate::audio_prompt::problem(&draft.text.text, &draft.files, true).is_none());
        assert!(composer.outgoing.is_empty());
    }
}
pub fn poll(s: &mut State, tx: &mut rune::Tx) -> bool {
    for draft in s.composer.drafts.values_mut() {
        if draft.text.text.is_empty() {
            draft.before_screen = None;
        }
    }
    let session = &mut s.composer.screen;
    let Some(events) = &session.events else {
        return false;
    };
    let event = match events.try_recv() {
        Ok(event) => event,
        Err(mpsc::TryRecvError::Empty) => {
            tx.wake_after(Duration::from_millis(100));
            return false;
        }
        Err(_) => Event::Reviewed(Err("Screen recorder stopped".into())),
    };
    let key = std::mem::take(&mut session.key);
    *session = Session::default();
    match event {
        Event::Reviewed(Ok(Some(result))) => {
            if stage(&mut s.composer, &key, result).is_err() {
                s.composer.screen.failed_draft = Some(key);
            } else if s.draft_key() == Some(&key) {
                tx.focus(format!("composer-{key}"), true);
            }
        }
        Event::Reviewed(Ok(None)) => (),
        Event::Reviewed(Err(_)) => session.failed_draft = Some(key),
        Event::Uploaded {
            completed,
            status,
            text,
            files,
            delivery,
        } => {
            let unchanged = s.draft_key() == Some(&key)
                && s.composer
                    .drafts
                    .get(&key)
                    .is_some_and(|d| d.text.text == text && d.files == files);
            // Replace only acknowledged placeholders, preserving order and retrying only missing uploads.
            for (id, file) in completed {
                if let Some(slot) = s
                    .composer
                    .drafts
                    .get_mut(&key)
                    .and_then(|d| d.files.iter_mut().find(|f| f.id == id))
                {
                    if let Some(bytes) = s.composer.pills.screenshots.remove(&id) {
                        s.composer.pills.load(&file.id, (*bytes).clone());
                    }
                    *slot = file;
                } else {
                    crate::upload_refs::removed(s, &file.id);
                }
            }
            if let Err(e) = status {
                s.composer.error = Some(e);
                return true;
            }
            if !unchanged {
                s.composer.error =
                    Some("Return to the original screen prompt and send again.".into());
                return true;
            }
            crate::composer::send(s, tx, &delivery);
        }
    }
    true
}
