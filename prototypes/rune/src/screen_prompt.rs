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
    Uploaded(Vec<File>, Vec<Image>, Result<(), String>, String, String),
}
#[derive(Default)]
pub struct Session {
    pub key: String,
    pub failed_draft: Option<String>,
    result: Option<ResultData>,
    uploaded: Vec<File>,
    events: Option<mpsc::Receiver<Event>>,
    lifeline: Option<std::process::ChildStdin>,
}
impl Session {
    pub fn active(&self) -> bool {
        self.events.is_some()
    }
    pub fn ready(&self, key: &str) -> bool {
        self.key == key && self.result.is_some()
    }
    pub fn blocks(&self, key: &str) -> bool {
        self.key == key && self.active()
    }
    pub fn count(&self) -> usize {
        self.result.as_ref().map_or(0, |r| r.files.len())
    }
}
fn root() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let root =
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("ThreadDeck/screen-prompts-v1");
    (root.join("app/main.py").is_file() && root.join("venv/Scripts/python.exe").is_file())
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
        && s.draft_key().is_some_and(|k| {
            !s.composer.blocked(k)
                && !s
                    .composer
                    .drafts
                    .get(k)
                    .is_some_and(|d| d.files.iter().any(|f| f.audio_prompt))
        })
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
    let mut command = Command::new(root.join("venv/Scripts/python.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .current_dir(root)
        .args(["-E", "-s", "app/main.py"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    writeln!(input, "{options}")?;
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let valid = child
            .stdout
            .take()
            .unwrap()
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .is_ok()
            && bytes.len() <= 32 * 1024 * 1024;
        if !valid {
            let _ = child.kill();
        }
        let result = if !child.wait().is_ok_and(|s| s.success()) || !valid {
            Err("Screen recorder failed. Check installation.".into())
        } else if bytes.is_empty() {
            Ok(None)
        } else {
            serde_json::from_slice::<ResultData>(&bytes)
                .ok()
                .filter(|r| r.v == 1 && !r.text.is_empty() && r.files.len() <= 8)
                .map(Some)
                .ok_or_else(|| "Invalid screen recording".to_string())
        };
        let _ = send.send(Event::Reviewed(result));
    });
    Ok(Session {
        key,
        events: Some(receive),
        lifeline: Some(input),
        ..Default::default()
    })
}
fn upload(port: u16, image: Image) -> Result<File, String> {
    #[cfg(windows)]
    {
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
        let result = crate::upload_refs::upload(|owner| {
            crate::client::upload_bytes(port, &image.name, &bytes, owner)
        })?;
        let mut file: File = serde_json::from_value(result).map_err(|e| e.to_string())?;
        if !file.available || file.name != image.name || uuid::Uuid::parse_str(&file.id).is_err() {
            return Err("Invalid screenshot receipt".into());
        }
        file.size = Some(bytes.len() as u64);
        file.audio_prompt = false;
        Ok(file)
    }
    #[cfg(not(windows))]
    {
        let _ = (port, image);
        Err("Screen prompts require Windows".into())
    }
}
pub fn prepare(s: &mut State, tx: &mut rune::Tx, key: &str, delivery: &str) -> bool {
    if !s.composer.screen.ready(key) {
        return false;
    }
    let draft = s.composer.drafts.entry(key.into()).or_default();
    let original = draft.text.text.clone();
    let session = &mut s.composer.screen;
    let result = session.result.as_ref().unwrap();
    if original.trim_start().starts_with('/')
        || draft.files.iter().any(|f| f.audio_prompt)
        || draft.files.len() + result.files.len() + session.uploaded.len() > 10
        || original.encode_utf16().count() + result.text.encode_utf16().count() + 2 > 50_000
    {
        s.composer.error = Some(
            "Remove commands or audio and check prompt/attachment limits before sending.".into(),
        );
        return true;
    }
    let files = std::mem::take(&mut session.result.as_mut().unwrap().files);
    let (send, receive) = mpsc::channel();
    session.events = Some(receive);
    let port = s.port;
    let delivery = delivery.to_string();
    std::thread::spawn(move || {
        let mut completed = Vec::new();
        let mut files = files.into_iter();
        let mut pending = Vec::new();
        let mut status = Ok(());
        while let Some(file) = files.next() {
            match upload(
                port,
                Image {
                    name: file.name.clone(),
                    data: file.data.clone(),
                },
            ) {
                Ok(f) => completed.push(f),
                Err(e) => {
                    pending.push(file);
                    pending.extend(files);
                    status = Err(e);
                    break;
                }
            }
        }
        let _ = send.send(Event::Uploaded(
            completed, pending, status, original, delivery,
        ));
    });
    tx.wake_after(Duration::from_millis(100));
    true
}
pub fn poll(s: &mut State, tx: &mut rune::Tx) -> bool {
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
    session.events = None;
    session.lifeline = None;
    match event {
        Event::Reviewed(Ok(Some(result))) => session.result = Some(result),
        Event::Reviewed(result) => {
            let failed_draft = result.err().map(|_| std::mem::take(&mut session.key));
            *session = Session { failed_draft, ..Default::default() };
        }
        Event::Uploaded(files, pending, status, original, delivery) => {
            session.uploaded.extend(files);
            session.result.as_mut().unwrap().files = pending;
            if let Err(e) = status {
                s.composer.error = Some(e);
                return true;
            }
            let key = session.key.clone();
            if s.draft_key() != Some(&key)
                || s.composer
                    .drafts
                    .get(&key)
                    .is_none_or(|d| d.text.text != original)
            {
                s.composer.error =
                    Some("Return to the original screen prompt and send again.".into());
                return true;
            }
            let mut finished = std::mem::take(&mut s.composer.screen);
            let draft = s.composer.drafts.get_mut(&key).unwrap();
            draft.files.append(&mut finished.uploaded);
            draft.text = rune::TextEdit::new(
                format!("{}\n\n{}", original, finished.result.unwrap().text)
                    .trim_start()
                    .to_owned(),
            );
            crate::composer::send(s, tx, &delivery);
        }
    }
    true
}
