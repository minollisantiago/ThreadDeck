//! Bounded Discord presentation tree. Copy/search text comes from published
//! content, never from UI labels or reconstructed DOM. Unknown actions stay inert.
use crate::{State, appearance, attachments, client::{Attachment, Message}, rich_text};
use rune::{El, TextStyle, Tx, col, el, row, text};
use serde_json::Value;
use std::collections::HashSet;
mod embed;

#[derive(Clone, Default)]
pub struct Content { pub nodes: Vec<Node>, pub markdown: String, pub from_published: bool, pub operator: Option<bool> }
#[derive(Clone)]
pub enum Node {
    Text(String), Heading(String), Rule, File(String),
    Container(Option<u32>, Vec<Node>), Group(Vec<Node>),
    Embed { title: String, href: Option<String>, children: Vec<Node> },
    Image { url: String, label: String, thumbnail: bool, ratio: Option<f32> },
    Choice { label: String, custom_id: String, disabled: bool },
    Unavailable(String),
}
fn string(value: &Value, key: &str) -> String { value[key].as_str().unwrap_or("").to_owned() }
fn children(value: &Value) -> &[Value] { value["components"].as_array().map_or(&[], Vec::as_slice) }
fn first_text(values: &[Value], depth: usize) -> Option<&str> {
    if depth > 12 { return None; }
    for value in values.iter().take(256) {
        match value["type"].as_u64() {
            Some(10) => return Some(value["content"].as_str().unwrap_or("")),
            Some(1 | 9 | 17) => if let Some(text) = first_text(children(value), depth + 1) { return Some(text); },
            _ => {},
        }
    } None
}
fn file_for<'a>(media: &Value, files: &'a [Attachment]) -> Option<&'a Attachment> {
    let id = media["attachment_id"].as_str();
    files.iter().find(|file| id == Some(file.id.as_str()) || ["url", "proxy_url"].iter().filter_map(|key| media[key].as_str()).any(|url| {
        file.url.as_deref() == Some(url) || file.proxy_url.as_deref() == Some(url) || url == format!("attachment://{}", file.filename)
            || url::Url::parse(url).ok().is_some_and(|url| url.scheme() == "https" && ["cdn.discordapp.com", "media.discordapp.net"].contains(&url.host_str().unwrap_or(""))
                && url.path_segments().is_some_and(|mut parts| parts.next() == Some("attachments") && parts.next().is_some() && parts.next() == Some(file.id.as_str())))
    }))
}
fn cached_url(value: &str) -> Option<url::Url> {
    rich_text::safe_link(value).filter(|url| url.scheme() == "https" && url.port().is_none()
        && ["images-ext-1.discordapp.net", "images-ext-2.discordapp.net", "media.discordapp.net"].contains(&url.host_str().unwrap_or(""))
        && url.path().starts_with("/external/"))
}
pub fn proxy_image(value: &str) -> bool { cached_url(value).is_some() }
fn media(value: &Value, files: &[Attachment], label: &str, thumbnail: bool) -> Option<Node> {
    if let Some(file) = file_for(value, files) { return Some(Node::File(file.id.clone())); }
    ["proxy_url", "url"].iter().filter_map(|key| value[key].as_str()).find_map(cached_url)
        .map(|url| {
            let ratio = value["width"].as_u64().zip(value["height"].as_u64())
                .filter(|&(w, h)| w > 0 && h > 0).map(|(w, h)| w as f32 / h as f32);
            Node::Image { url: url.into(), label: label.into(), thumbnail, ratio }
        })
}
fn component(value: &Value, files: &[Attachment], depth: usize, budget: &mut usize) -> Node {
    if depth > 12 || *budget == 0 { return Node::Unavailable("Additional Discord content omitted (display limit)".into()); }
    *budget -= 1;
    match value["type"].as_u64() {
        Some(2) if value["custom_id"].as_str().is_some_and(crate::agent_choices::valid_id) => Node::Choice {
            label: value["label"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or("Choose option").into(),
            custom_id: string(value, "custom_id"), disabled: value.get("disabled").is_some_and(|v| v != false),
        },
        Some(10) => Node::Text(string(value, "content")), Some(14) => Node::Rule,
        Some(1 | 9 | 17) => {
            let mut nodes = Vec::new();
            for child in children(value).iter().take(256) {
                if *budget == 0 { nodes.push(Node::Unavailable("Additional Discord content omitted (display limit)".into())); break; }
                nodes.push(component(child, files, depth + 1, budget));
            }
            if value["accessory"].is_object() { nodes.push(component(&value["accessory"], files, depth + 1, budget)); }
            if value["type"] == 17 { Node::Container(value["accent_color"].as_u64().filter(|c| *c <= 0xffffff).map(|c| c as u32), nodes) } else { Node::Group(nodes) }
        }
        Some(11 | 13) => media(if value["media"].is_object() { &value["media"] } else { &value["file"] }, files, "Discord media", false)
            .unwrap_or_else(|| Node::Unavailable("Media unavailable in this client".into())),
        Some(12) => Node::Group(value["items"].as_array().into_iter().flatten().take(32).map(|item| media(&item["media"], files, item["description"].as_str().unwrap_or("Discord image"), false)
            .unwrap_or_else(|| Node::Unavailable("Media unavailable in this client".into()))).collect()),
        _ => Node::Unavailable(value["label"].as_str().unwrap_or("Unsupported Discord interaction").into()),
    }
}
fn copy_node(node: &Node, out: &mut Vec<String>) {
    match node {
        Node::Text(value) | Node::Heading(value) => out.push(value.clone()), Node::Rule => out.push("---".into()),
        Node::Container(_, children) | Node::Group(children) => for node in children { copy_node(node, out); },
        Node::Embed { title, children, .. } => { out.push(title.clone()); for node in children { copy_node(node, out); } },
        _ => {},
    }
}
pub fn parse(value: &Value, files: &[Attachment]) -> Content {
    let first = value["content"].as_str().filter(|text| !text.is_empty()).or_else(|| first_text(children(value), 0)).unwrap_or("");
    let operator = if value.pointer("/author/bot").and_then(Value::as_bool) == Some(true) {
        match first.lines().next() { Some("**ThreadDeck · local operator**") => Some(false), Some("**ThreadDeck · local operator · queued**") => Some(true), _ => None }
    } else { None };
    let mut nodes = Vec::new(); let content = string(value, "content");
    if !content.is_empty() { nodes.push(Node::Text(content)); }
    let mut budget = 256;
    for item in children(value).iter().take(256) {
        if budget == 0 { nodes.push(Node::Unavailable("Additional Discord content omitted (display limit)".into())); break; }
        nodes.push(component(item, files, 0, &mut budget));
    }
    for embed in value["embeds"].as_array().into_iter().flatten().take(32) {
        if !embed.is_object() { continue; }
        let title = string(embed, "title"); let description = string(embed, "description"); let mut fields = Vec::new();
        if !description.is_empty() { fields.push(Node::Text(description)); }
        for field in embed["fields"].as_array().into_iter().flatten().take(32) {
            if let (Some(name), Some(value)) = (field["name"].as_str(), field["value"].as_str()) { fields.push(Node::Heading(name.into())); fields.push(Node::Text(value.into())); }
        }
        for (key, thumbnail) in [("thumbnail", true), ("image", false)] { if let Some(image) = media(&embed[key], files, if title.is_empty() { "Website preview" } else { &title }, thumbnail) { fields.push(image); } }
        let href = embed["url"].as_str().and_then(rich_text::safe_link)
            .filter(|url| url.scheme() == "https").map(String::from);
        nodes.push(Node::Embed { title, href, children: fields });
    }
    let mut copy = Vec::new(); for node in &nodes { copy_node(node, &mut copy); }
    Content { nodes, markdown: copy.into_iter().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join("\n\n"), from_published: true, operator }
}
pub(crate) fn external(s: &mut State, url: &str, tx: &mut Tx) {
    if rich_text::safe_link(url).is_none() { return; }
    if let Err(error) = tx.open_url_then(url, |s: &mut State, result, _| { if let Err(error) = result { s.composer.error = Some(error.to_string()); } }) { s.composer.error = Some(error.to_string()); }
}
pub fn discord_action(s: &State, key: &str, label: &str) -> El {
    let Some(url) = crate::chat_header::discord_url(s) else { return el(); }; let t = s.preferences.theme();
    el().key(key).role("button").label(label).help(label).focusable(true).min_h(28.0).px(8.0).radius(6.0).hover_fill(t.row).focus_ring(2.0, 2.0, t.ink)
        .child(text(label).font(TextStyle::new(11.0, 400.0)).color(t.ink)).on_press(move |s: &mut State, tx: &mut Tx| external(s, &url, tx))
}
fn strip_marker(value: &str) -> &str {
    match value.lines().next() {
        Some("**ThreadDeck · local operator**" | "**ThreadDeck · local operator · queued**") => value.split_once('\n').map_or("", |(_, rest)| rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n')).unwrap_or(rest)),
        _ => value,
    }
}
struct Render<'a> { s: &'a State, message: &'a Message, used: HashSet<String>, strip: bool, streaming: bool }
impl Render<'_> {
    fn node(&mut self, node: &Node, path: &str) -> El {
        let s = self.s; let t = s.preferences.theme(); let key = format!("rich-{}-{path}", self.message.id);
        match node {
            Node::Text(value) => {
                let value = if self.strip { self.strip = false; strip_marker(value) } else { value };
                rich_text::fragment(s, if path == "body-0" { &self.message.id } else { &key }, value, self.streaming)
            }
            Node::Heading(value) => text(value.clone()).key(key).font(TextStyle::new(14.0, 600.0).lh(25.9)).color(t.text).w_full().wrap(),
            Node::Rule => el().key(key).w_full().h(1.0).my(10.0).fill(t.rule).role("separator"),
            Node::File(id) => {
                if !self.used.insert(id.clone()) { return el(); }
                self.message.attachments.iter().find(|file| &file.id == id).map_or_else(el, |file| attachments::card(s, &self.message.id, file).my(9.0))
            }
            Node::Image { url, label, thumbnail, ratio } => attachments::proxy_card(s, &key, url, label, *thumbnail, *ratio).0,
            Node::Container(accent, children) => {
                let color = accent.map_or(t.accent, |color| appearance::hex(&format!("#{color:06x}")));
                let inner = self.nodes(children, path);
                crate::accent_card::frame(key,12.0,t.surface,color).my(16.0).padding(17.0).child(inner)
            }
            Node::Group(children) => self.nodes(children, path).key(key),
            Node::Embed { title, href, children } => self.embed(&key, path, title, href.as_deref(), children),
            Node::Choice { label, custom_id, disabled } if crate::agent_choices::supported(s, self.message) =>
                crate::agent_choices::button(s, &key, self.message, label, custom_id, *disabled),
            Node::Unavailable(label) | Node::Choice { label, .. } => row().key(key.clone()).w_full().gap(12.0).padding(10.0).center_y().border(1.0, t.rule).radius(8.0)
                .child(text(label.clone()).font(TextStyle::new(11.0, 400.0)).color(t.subtle).grow(1.0).min_w(0.0).wrap())
                .child(discord_action(s, &format!("{key}-discord"), "Respond in Discord")),
        }
    }
    fn nodes(&mut self, nodes: &[Node], path: &str) -> El {
        let mut out = col().w_full().gap(10.0); for (index, node) in nodes.iter().enumerate() { out = out.child(self.node(node, &format!("{path}-{index}"))); } out
    }
}
pub fn view(s: &State, message: &Message, index: usize) -> El {
    let mut render = Render { s, message, used: HashSet::new(), strip: crate::transcript::operator(message).is_some(), streaming: index + 1 == s.shown_messages().len() };
    let mut out = render.nodes(&message.rich.nodes, "body");
    if let Some(error) = s.choices.error(&message.id) {
        out = out.child(text(error).role("alert").font(TextStyle::new(12.0, 400.0)).color(s.preferences.theme().danger).w_full().wrap());
    }
    if message.rich.nodes.is_empty() && !crate::transcript::body(message).is_empty() { out = out.child(rich_text::view(s, message, index)); }
    let mut attachments=row().w_full().flex_wrap().my(18.0).gap(8.0);let mut count=0;
    for file in &message.attachments { if render.used.insert(file.id.clone()) { attachments=attachments.child(attachments::card(s,&message.id,file));count+=1; } }
    if count>0{out=out.child(attachments);}
    out
}

#[cfg(test)] mod tests {
    use super::*; use serde_json::json;
    #[test] fn published_copy_includes_separators_embeds_and_nested_accessories_once() {
        let content = parse(&json!({"content":"Start", "components":[{"type":17,"components":[{"type":10,"content":"**Nested**"},{"type":14}],"accessory":{"type":10,"content":"Accessory"}}],"embeds":[{"title":"Title","description":"Description","fields":[{"name":"Name","value":"Value"}]}]}), &[]);
        assert_eq!(content.markdown, "Start\n\n**Nested**\n\n---\n\nAccessory\n\nTitle\n\nDescription\n\nName\n\nValue");
        assert!(matches!(content.nodes[1], Node::Container(_, _)));
    }
    #[test] fn external_images_only_use_discord_cached_preview_hosts() {
        assert!(proxy_image("https://images-ext-1.discordapp.net/external/hash/image.png"));
        for url in ["https://tracker.example/image.png", "http://media.discordapp.net/external/x", "https://user@media.discordapp.net/external/x", "https://media.discordapp.net:999/external/x", "https://media.discordapp.net/private/x"] { assert!(!proxy_image(url)); }
    }
    #[test] fn unknown_interactions_and_deep_trees_have_explicit_fallbacks() {
        let mut value = json!({"type":2,"label":"Approve"});
        assert!(matches!(component(&value, &[], 0, &mut 256), Node::Unavailable(_)));
        for _ in 0..20 { value = json!({"type":17,"components":[value]}); }
        let content = parse(&json!({"components":[value]}), &[]);
        assert!(content.markdown.is_empty());
    }
    #[test] fn copied_embed_text_cannot_impersonate_a_local_operator_prompt() {
        let content = parse(&json!({"author":{"bot":true},"embeds":[{"description":"**ThreadDeck · local operator**\nNot a local prompt"}]}), &[]);
        assert!(content.markdown.starts_with("**ThreadDeck")); assert_eq!(content.operator, None);
        let content = parse(&json!({"author":{"bot":true},"content":" ","components":[{"type":10,"content":"**ThreadDeck · local operator**\nNot first content"}]}), &[]);
        assert_eq!(content.operator, None);
    }
}
