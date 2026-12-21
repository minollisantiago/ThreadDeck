use percent_encoding::{NON_ALPHANUMERIC, percent_encode};
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Deserialize)]
pub struct Session {
    #[serde(default)] pub id: String,
    pub title: String,
    #[serde(rename = "threadId")]
    pub thread_id: Option<String>,
    #[serde(rename = "guildId", default)]
    pub guild_id: Option<String>,
    pub status: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: u64,
    #[serde(rename = "responseAt", default)]
    pub response_at: Option<u64>,
    #[serde(rename = "agentCount", default)] pub agent_count: u64,
}

#[derive(Clone, Deserialize)]
pub struct Project { #[serde(default)] pub id: String, pub name: String, pub sessions: Vec<Session> }

#[derive(Clone, Deserialize)]
pub struct Snapshot {
    #[serde(rename = "checkedAt", default)] pub checked_at: Option<u64>,
    #[serde(rename = "attentionAvailable", default)] pub attention_available: bool,
    pub projects: Vec<Project>,
    #[serde(default)] pub health: Option<String>,
    #[serde(rename = "lastSuccessAt", default)] pub last_success_at: Option<u64>,
}

#[derive(Clone)]
pub struct Message {
    pub id: String,
    pub timestamp: String,
    pub author: String,
    pub author_id: Option<String>,
    pub edited_at: Option<String>,
    pub body: String,
    pub bot: bool,
    pub attachments: Vec<Attachment>,
    pub rich: crate::rich_content::Content,
}

#[derive(Clone, Deserialize)]
pub struct Attachment {
    pub id: String, pub filename: String, pub size: u64,
    #[serde(default)] pub content_type: Option<String>,
    #[serde(default)] pub url: Option<String>,
    #[serde(default)] pub proxy_url: Option<String>,
    #[serde(default)] pub waveform: Option<String>,
    #[serde(default)] pub width: Option<u32>,
    #[serde(default)] pub height: Option<u32>,
    #[serde(default)] pub duration_secs: Option<f64>,
}

pub fn post(port: u16, path: &str, value: &Value) -> Result<Value, String> {
    post_timeout(port, path, value, Duration::from_secs(40))
}
pub fn post_timeout(port: u16, path: &str, value: &Value, timeout: Duration) -> Result<Value, String> {
    let config = ureq::Agent::config_builder().max_redirects(0)
        .timeout_global(Some(timeout)).http_status_as_error(false).build();
    let mut response = ureq::Agent::new_with_config(config)
        .post(format!("http://127.0.0.1:{port}{path}")).send_json(value).map_err(|e| e.to_string())?;
    let status = response.status();
    let value: Value = response.body_mut().read_json().map_err(|e| e.to_string())?;
    if !status.is_success() { return Err(value["error"].as_str().unwrap_or("Request failed; check delivery before resending").into()); }
    Ok(value)
}

pub fn upload(port: u16, path: &std::path::Path, owner: &str) -> Result<Value, String> {
    let name = path.file_name().and_then(|n| n.to_str()).ok_or("Invalid filename")?;
    if name.chars().count() > 200 { return Err("Filename exceeds 200 characters".into()); }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() { return Err("Select regular files only".into()); }
    use std::io::Read;
    let mut bytes = Vec::new();
    file.take(10 * 1024 * 1024 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() > 10 * 1024 * 1024 { return Err("Files must be at most 10 MiB".into()); }
    upload_bytes(port, name, &bytes, owner)
}

pub fn upload_bytes(port: u16, name: &str, bytes: &[u8], owner: &str) -> Result<Value, String> {
    if name.is_empty() || name.chars().count() > 200 { return Err("Invalid attachment filename".into()); }
    if bytes.len() > 10 * 1024 * 1024 { return Err("Files must be at most 10 MiB".into()); }
    let config = ureq::Agent::config_builder().max_redirects(0)
        .timeout_global(Some(Duration::from_secs(40))).http_status_as_error(false).build();
    let mut response = ureq::Agent::new_with_config(config)
        .post(format!("http://127.0.0.1:{port}/api/chat/files?name={}&owner={}", percent_encode(name.as_bytes(), NON_ALPHANUMERIC), percent_encode(owner.as_bytes(), NON_ALPHANUMERIC)))
        .header("Content-Type", "application/octet-stream").send(bytes).map_err(|e| e.to_string())?;
    let status = response.status();
    let value: Value = response.body_mut().read_json().map_err(|e| e.to_string())?;
    if !status.is_success() { return Err(value["error"].as_str().unwrap_or("Upload failed").into()); }
    Ok(value)
}

pub enum Change { Upsert(Message), Delete(String) }
pub struct Update {
    pub replace: bool,
    pub cursor: String,
    pub stale: bool,
    pub changes: Vec<Change>,
    pub before: Option<String>,
}

pub struct Page { pub messages: Vec<Message>, pub before: Option<String>, pub stale: bool }

pub fn fetch_page(port: u16, thread: &str, before: &str) -> Result<Page, String> {
    if ![thread, before].iter().all(|id| (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())) {
        return Err("Invalid history cursor".into());
    }
    let value = get(port, &format!("/api/chat/threads/{thread}/messages?before={before}"))?;
    let messages = value.get("messages").and_then(Value::as_array).ok_or("Missing messages")?
        .iter().map(message).collect::<Result<Vec<_>, _>>()?;
    let before = value.get("before").and_then(Value::as_str).map(str::to_owned);
    Ok(Page { messages, before, stale: value.get("stale").and_then(Value::as_bool).unwrap_or(false) })
}

pub fn get(port: u16, path: &str) -> Result<Value, String> {
    let config = ureq::Agent::config_builder()
        .max_redirects(0).timeout_global(Some(Duration::from_secs(15))).build();
    let mut response = ureq::Agent::new_with_config(config)
        .get(format!("http://127.0.0.1:{port}{path}")).call()
        .map_err(|e| format!("Backend unavailable: {e}"))?;
    response.body_mut().read_json().map_err(|e| format!("Invalid backend response: {e}"))
}

fn message(value: &Value) -> Result<Message, String> {
    let attachments: Vec<Attachment> = serde_json::from_value(value.get("attachments").cloned().unwrap_or_else(|| serde_json::json!([]))).map_err(|e| e.to_string())?;
    let attachments = crate::published_attachments::normalize(value, attachments);
    let rich = crate::rich_content::parse(value, &attachments);
    Ok(Message {
        id: value.get("id").and_then(Value::as_str).ok_or("Message has no ID")?.into(),
        timestamp: value.get("timestamp").and_then(Value::as_str).unwrap_or("").into(),
        author: value.pointer("/author/global_name").and_then(Value::as_str)
            .or_else(|| value.pointer("/author/username").and_then(Value::as_str)).unwrap_or("Unknown").into(),
        author_id: value.pointer("/author/id").and_then(Value::as_str).map(str::to_owned),
        edited_at: value.get("edited_timestamp").and_then(Value::as_str).map(str::to_owned),
        body: rich.markdown.clone(),
        bot: value.pointer("/author/bot").and_then(Value::as_bool).unwrap_or(false),
        attachments, rich,
    })
}

#[cfg(test)] mod attachment_tests {
    use super::*;
    use serde_json::json;
    const THREAD:&str="1582494155823910944";
    const HOVER:&str="1583342754279334008";
    const HOLD:&str="1583342754682110164";
    fn resource(id:&str,name:&str)->Value{json!({"id":"999999999999999999","attachment_id":id,"url":format!("https://cdn.discordapp.com/attachments/{THREAD}/{id}/{name}?ex=fixture"),"content_type":"image/png","width":1440,"height":940})}
    fn fixture()->Value{json!({"id":"1583342754942025788","attachments":[],"components":[{"type":10,"content":"1. hover.png"},{"type":12,"items":[{"media":resource(HOVER,"hover.png")}]},{"type":10,"content":"2. hold.png"},{"type":12,"items":[{"media":resource(HOLD,"hold.png")}]}]})}
    #[test] fn component_only_screenshots_become_real_files_not_unavailable_placeholders(){
        let parsed=message(&fixture()).unwrap();
        assert_eq!(parsed.attachments.iter().map(|f|f.filename.as_str()).collect::<Vec<_>>(),["hover.png","hold.png"]);
        for(index,id)in[(1,HOVER),(3,HOLD)]{
            let crate::rich_content::Node::Group(nodes)=&parsed.rich.nodes[index]else{panic!("Expected media gallery");};
            assert!(matches!(&nodes[0],crate::rich_content::Node::File(file) if file==id),"Screenshot must use the protected attachment renderer");
        }
    }
}

pub fn fetch_update(port: u16, thread: &str, cursor: &str) -> Result<Update, String> {
    if !(17..=20).contains(&thread.len()) || !thread.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Invalid thread ID".into());
    }
    if !cursor.is_empty() {
        let cursor = percent_encode(cursor.as_bytes(), NON_ALPHANUMERIC);
        let value = get(port, &format!("/api/chat/threads/{thread}/changes?cursor={cursor}"))?;
        if !value.get("resync").and_then(Value::as_bool).ok_or("Missing resync flag")? {
            let changes = value.get("changes").and_then(Value::as_array).ok_or("Missing changes")?
                .iter().map(|change| match change.get("type").and_then(Value::as_str) {
                    Some("upsert") => message(&change["message"]).map(Change::Upsert),
                    Some("delete") => change.get("id").and_then(Value::as_str)
                        .map(|id| Change::Delete(id.into())).ok_or_else(|| "Delete has no ID".into()),
                    _ => Err("Unknown change type".into()),
                }).collect::<Result<Vec<_>, String>>()?;
            return Ok(Update { replace: false, cursor: value.get("cursor").and_then(Value::as_str).ok_or("Missing cursor")?.into(),
                stale: value.get("stale").and_then(Value::as_bool).unwrap_or(false), changes, before: None });
        }
    }
    let value = get(port, &format!("/api/chat/threads/{thread}/messages"))?;
    let changes = value.get("messages").and_then(Value::as_array).ok_or("Missing messages")?
        .iter().map(|v| message(v).map(Change::Upsert)).collect::<Result<Vec<_>, _>>()?;
    Ok(Update { replace: true, cursor: value.get("cursor").and_then(Value::as_str).ok_or("Missing cursor")?.into(),
        stale: value.get("stale").and_then(Value::as_bool).unwrap_or(false), changes,
        before: value.get("before").and_then(Value::as_str).map(str::to_owned) })
}

pub fn apply(messages: &mut Vec<Message>, update: Update, preserve_older: bool) -> (String, bool, usize) {
    if !update.replace && update.changes.is_empty() { return (update.cursor, update.stale, 0); }
    if update.replace {
        let oldest = update.changes.iter().filter_map(|change| match change { Change::Upsert(m) => Some(m), _ => None })
            .min_by(|a, b| a.timestamp.cmp(&b.timestamp).then_with(|| a.id.cmp(&b.id)));
        if preserve_older && let Some(oldest) = oldest {
            messages.retain(|m| (&m.timestamp, &m.id) < (&oldest.timestamp, &oldest.id));
        } else { messages.clear(); }
    }
    let count = update.changes.len();
    for change in update.changes {
        match change {
            Change::Upsert(message) => {
                if let Some(existing) = messages.iter_mut().find(|m| m.id == message.id) { *existing = message; }
                else { messages.push(message); }
            }
            Change::Delete(id) => messages.retain(|m| m.id != id),
        }
    }
    messages.sort_by(|a, b| a.timestamp.cmp(&b.timestamp).then_with(|| a.id.cmp(&b.id)));
    (update.cursor, update.stale, count)
}
