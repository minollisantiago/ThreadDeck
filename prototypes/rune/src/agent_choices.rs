//! Direct replies to Kimaki agent buttons. Discord message edits remain authoritative.
use crate::{State, client::{self, Message}, identity, rich_content::Node};
use rune::{El, Latest, TextStyle, row, text};
use std::{collections::HashMap, sync::LazyLock};

pub fn valid_id(id: &str) -> bool {
    static ID: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^action_button:[a-f0-9]{16}:[0-9]+$").unwrap());
    ID.is_match(id)
}

pub fn supported(s: &State, message: &Message) -> bool {
    !s.demo && !s.replay_mode && message.bot && identity::valid_id(&message.id)
        && s.thread.as_deref().is_some_and(identity::valid_id) && s.controls.supports("agent-buttons")
}

fn enabled(nodes: &[Node], id: &str) -> bool {
    nodes.iter().any(|node| match node {
        Node::Choice { custom_id, disabled, .. } => custom_id == id && !disabled,
        Node::Container(_, children) | Node::Group(children) => enabled(children, id),
        _ => false,
    })
}

struct Answer {
    id: String,
    worker: Latest<Result<(), String>>,
    result: Option<Result<(), String>>,
}

// Each Discord message has its own worker so answering a different question
// cannot supersede an in-flight write. Message IDs are globally unique.
#[derive(Default)]
pub struct Choices(HashMap<String, Answer>);

impl Choices {
    pub fn poll(&mut self, messages: &[Message]) -> bool {
        let mut changed = false;
        self.0.retain(|message, answer| {
            if let Some(result) = answer.worker.take() {
                answer.result = Some(result);
                changed = true;
            }
            answer.result.is_none() || messages.iter().rev().any(|m| m.id == *message &&
                (answer.result.as_ref().is_some_and(Result::is_err) || enabled(&m.rich.nodes, &answer.id)))
        });
        changed
    }

    pub fn error(&self, message: &str) -> Option<&str> {
        self.0.get(message)?.result.as_ref()?.as_ref().err().map(String::as_str)
    }
}

fn choose(s: &mut State, thread: &str, message: &str, id: &str) {
    if s.transcript_stale || s.thread.as_deref() != Some(thread) || s.choices.0.contains_key(message) { return; }
    let Some(current) = s.messages.iter().find(|m| m.id == message) else { return; };
    if !supported(s, current) || !enabled(&current.rich.nodes, id) { return; }

    let worker = Latest::default();
    if let Some(waker) = &s.desktop_waker { worker.set_waker(waker.clone()); }
    let path = format!("/api/chat/threads/{thread}/action");
    let body = serde_json::json!({ "messageId": message, "customId": id });
    worker.request((s.port, path, body), |(port, path, body)| {
        let reply = client::post(port, &path, &body)?;
        if reply["submitted"] == true { Ok(()) }
        else { Err("Choice delivery could not be confirmed. Check the conversation.".into()) }
    });
    s.choices.0.insert(message.into(), Answer { id: id.into(), worker, result: None });
}

pub fn button(s: &State, key: &str, message: &Message, label: &str, id: &str, disabled: bool) -> El {
    let t = s.preferences.theme();
    let answer = s.choices.0.get(&message.id);
    let locked = disabled || s.transcript_stale || answer.is_some();
    let status = answer.filter(|a| a.id == id).and_then(|a| match a.result {
        None => Some("Sending…"), Some(Ok(())) => Some("Selected"), Some(Err(_)) => None,
    });
    let thread = s.thread.clone().unwrap_or_default();
    let message = message.id.clone();
    let id = id.to_owned();
    let mut button = row().key(key).role("button").label(label).focusable(!locked).disabled(locked)
        .min_w(0.0).shrink().min_h(35.0).px(13.0).py(7.0).gap(15.0).center_y().radius(8.0)
        .fill(if status.is_some() { t.hover } else { t.row })
        .border(1.0, if status.is_some() { t.ink } else { crate::appearance::mix(t.text, t.rule, 0.12) }).focus_ring(2.0, 2.0, t.ink)
        .opacity(if locked && status.is_none() { 0.65 } else { 1.0 })
        .child(text(label).font(TextStyle::new(13.0, 600.0).lh(19.0)).color(t.text).min_w(0.0).shrink().wrap_anywhere());
    if let Some(status) = status {
        button = button.child(text(status).role("status").color(t.ink).font(TextStyle::new(11.0, 500.0)));
    } else {
        button = button.child(crate::shell::icon(s, "ArrowRight", 15.0, t.ink));
    }
    if !locked {
        button = button.hover_fill(t.hover).on_press(move |s: &mut State| choose(s, &thread, &message, &id));
    }
    row().w_full().child(button)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{BufRead, BufReader, Read, Write};

    const THREAD: &str = "100000000000000001";
    const MESSAGE: &str = "100000000000000002";
    const FIRST: &str = "action_button:0123456789abcdef:0";
    const SECOND: &str = "action_button:0123456789abcdef:1";

    fn fixture() -> State {
        let mut s = crate::initial();
        s.demo = false;
        s.replay_mode = false;
        s.transcript_stale = false;
        s.port = 0;
        s.thread = Some(THREAD.into());
        s.controls.info = Some(serde_json::from_value(json!({"protocol":1, "actor":"local-operator", "capabilities":["agent-buttons"]})).unwrap());
        let rich = crate::rich_content::parse(&json!({"components":[{"type":17,"components":[{"type":1,"components":[
            {"type":2,"custom_id":FIRST,"label":"First"}, {"type":2,"custom_id":SECOND,"label":"Second"},
            {"type":2,"custom_id":"action_button:0123456789abcdef:2","label":"Disabled","disabled":true},
            {"type":2,"custom_id":"perm:request:always","label":"Accept Always"}
        ]}]}]}), &[]);
        assert!(rich.markdown.is_empty());
        s.messages = vec![Message { id: MESSAGE.into(), bot: true, rich, timestamp: String::new(), author: "Kimaki".into(), author_id: None, edited_at: None, body: String::new(), attachments: vec![] }];
        s
    }

    #[test]
    fn rejects_disabled_stale_foreign_and_unsupported_choices() {
        let mut s = fixture();
        for id in ["action_button:0123456789abcdef:2", "perm:request:always", "action_button:0123456789abcdef:9"] {
            choose(&mut s, THREAD, MESSAGE, id);
        }
        choose(&mut s, MESSAGE, MESSAGE, FIRST);
        s.transcript_stale = true;
        choose(&mut s, THREAD, MESSAGE, FIRST);
        s.transcript_stale = false;
        s.messages[0].bot = false;
        choose(&mut s, THREAD, MESSAGE, FIRST);
        s.messages[0].bot = true;
        s.controls.info = None;
        choose(&mut s, THREAD, MESSAGE, FIRST);
        assert!(s.choices.0.is_empty());
    }

    #[test]
    fn posts_only_original_ids_and_locks_siblings_until_the_published_edit() {
        let mut s = fixture();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        s.port = listener.local_addr().unwrap().port();
        choose(&mut s, THREAD, MESSAGE, SECOND);
        choose(&mut s, THREAD, MESSAGE, FIRST);
        assert_eq!(s.choices.0[MESSAGE].id, SECOND);
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&stream);
        let mut headers = reader.by_ref().lines().map(Result::unwrap);
        assert_eq!(headers.next().unwrap(), format!("POST /api/chat/threads/{THREAD}/action HTTP/1.1"));
        let length = headers.take_while(|h| !h.is_empty()).filter_map(|h| h.to_lowercase().strip_prefix("content-length: ")?.parse::<usize>().ok()).last().unwrap();
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&body).unwrap(), json!({"messageId":MESSAGE,"customId":SECOND}));
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 18\r\n\r\n{\"submitted\":true}").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !s.choices.poll(&s.messages) {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(s.choices.0[MESSAGE].result, Some(Ok(())));
        choose(&mut s, THREAD, MESSAGE, FIRST);
        assert_eq!(s.choices.0[MESSAGE].id, SECOND);
        s.messages[0].rich = Default::default();
        s.choices.poll(&s.messages);
        assert!(s.choices.0.is_empty());
    }
}
