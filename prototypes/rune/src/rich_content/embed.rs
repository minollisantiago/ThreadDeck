//! Website previews: a right float, then a clearing image. Discord attachments
//! stay on the separate, message-scoped preview/download path.
use super::*;

const SIDE: f32 = 80.0 + 16.0;

fn linked(s: &State, key: &str, label: &str, href: Option<&str>, content: El) -> El {
    let Some(url) = href else { return content; };
    let url = url.to_owned();
    el().key(key).w_full().label(format!("Open {label}")).focusable(true)
        .focus_ring(2.0, 2.0, s.preferences.theme().ink).child(content)
        .on_press(move |s: &mut State, tx: &mut Tx| external(s, &url, tx)).role("link")
}

// Only split ordinary display text. Never cut a Markdown link, code fence or
// other structured source into independently parsed (and possibly unsafe) pieces.
fn plain(value: &str) -> bool {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    if value.len() > 16 * 1024 || value.contains("://") { return false; }
    let mut events = Parser::new_ext(value, pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    matches!(events.next(), Some(Event::Start(Tag::Paragraph)))
        && matches!(events.next(), Some(Event::Text(t)) if &*t == value)
        && matches!(events.next(), Some(Event::End(TagEnd::Paragraph))) && events.next().is_none()
}

struct Float { width: f32, remaining: f32 }
impl Float {
    fn text(&mut self, key: &str, value: &str, style: TextStyle, color: rune::Color) -> El {
        let run = |source: &str| text(source).selectable(true).font(style).color(color).w_full().wrap_anywhere();
        if self.remaining <= 0.0 { return run(value).key(key); }
        let line = style.line_px();
        let count = (self.remaining / line).ceil() as usize;
        let rows = rune::text::measure_lines_with(value, style, Some((self.width - SIDE).max(1.0)),
            rune::text::RichLayoutOptions::new().wrap_anywhere());
        let split = rows.get(count).map_or(value.len(), |(range, _)| range.start);
        self.remaining = (self.remaining - rows.len() as f32 * line).max(0.0);
        let mut body = col().key(key).w_full();
        if split > 0 {
            body = body.child(col().w_full().pr(SIDE).child(run(&value[..split]).key(format!("{key}-beside"))));
        }
        if split < value.len() {
            body = body.child(run(&value[split..]).key(format!("{key}-below")));
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const THUMB: &str = "https://images-ext-1.discordapp.net/external/demo/thumb.png";
    const IMAGE: &str = "https://media.discordapp.net/external/demo/full.png";
    const TARGET: &str = "https://example.com/article";

    fn fixture(href: &str, width: f32, decoded: bool) -> rune::Runtime<State> {
        let mut s = crate::initial();
        s.demo = true;
        if decoded {
            s.thumbnails.seed_preview(THUMB, 160, 80);
            s.thumbnails.seed_preview(IMAGE, 30, 60);
        }
        let raw = json!({"embeds":[{"title":"Article", "url":href,
            "thumbnail":{"url":"https://tracker.example/x", "proxy_url":THUMB},
            "description":"A long café example with several lines of selectable text beside the thumbnail, which can use the full card width again once the thumbnail ends. More words to wrap.",
            "image":{"url":IMAGE, "width":800, "height":400}}]});
        let message = Message { id:"fixture".into(), timestamp:String::new(), author:String::new(),
            author_id:None, edited_at:None, bot:true, body:String::new(), attachments:vec![], rich:parse(&raw, &[]) };
        s.messages = vec![message];
        let mut rt = rune::Runtime::new(s, |s,_| view(s,&s.messages[0],0), (width,1000.0), rune::Env::new(true,1.0));
        for i in 0..4 { rt.frame(i as f64 * 0.05); }
        rt
    }

    #[test]
    fn cached_images_open_only_the_article_and_preserve_layout_after_decode() {
        let loading = fixture(TARGET, 600.0, false);
        let mut rt = fixture(TARGET, 600.0, true);
        let rect = |suffix: &str| rt.presented(&format!("rich-fixture-body-0{suffix}")).unwrap().0;
        let thumb = rect("-thumbnail");
        let beside = rect("-0-beside");
        let below = rect("-0-below");
        let image = rect("-image");
        for suffix in ["-thumbnail", "-0-beside", "-0-below", "-image", ""] {
            assert_eq!(rect(suffix), loading.presented(&format!("rich-fixture-body-0{suffix}")).unwrap().0);
        }
        assert_eq!((thumb[2],thumb[3]), (80.0,80.0));
        assert_eq!(thumb[0] - beside[0] - beside[2], 16.0);
        assert!(below[1] >= thumb[1]+thumb[3]+10.0 && below[2] == 406.0);
        assert_eq!((image[2],image[3]),(406.0,203.0));
        assert!(image[1] >= below[1]+below[3]+11.9);
        assert!(rt.take_url_requests().is_empty());
        for suffix in ["thumbnail-link", "link", "image-link"] {
            rt.click(&format!("rich-fixture-body-0-{suffix}"));
            assert_eq!(rt.take_url_requests(), [TARGET]);
        }
    }

    #[test]
    fn embedded_attachments_retain_their_protected_lightbox_instead_of_linking_out() {
        let file: Attachment = serde_json::from_value(json!({"id":"100000000000000501", "filename":"photo.png", "size":125})).unwrap();
        let value = json!({"embeds":[{"title":"Photo", "url":TARGET,
            "thumbnail":{"url":"https://tracker.invalid/thumb"},
            "image":{"attachment_id":file.id,"proxy_url":IMAGE}}]});
        let content = parse(&value, &[file]);
        let Node::Embed { children, .. } = &content.nodes[0] else { panic!() };
        assert!(matches!(children.as_slice(), [Node::File(id)] if id == "100000000000000501"));
        assert_eq!(content.markdown, "Photo");
    }

    #[test]
    fn narrow_loading_layout_and_unsafe_links() {
        let rt = fixture("https://user:pass@example.com/", 300.0, false);
        let rect = |suffix: &str| rt.presented(&format!("rich-fixture-body-0{suffix}")).unwrap().0;
        let thumb = rect("-thumbnail");
        let beside = rect("-0-beside");
        let below = rect("-0-below");
        assert_eq!((thumb[2], thumb[3]), (80.0,80.0));
        assert_eq!(thumb[0] - beside[0] - beside[2], 16.0);
        assert!(below[1] >= thumb[1]+90.0 && below[2] == 266.0, "{thumb:?} {below:?}");
        assert_eq!(rect("-image")[3],140.0);
        for suffix in ["thumbnail-link", "link", "image-link"] {
            assert!(rt.presented(&format!("rich-fixture-body-0-{suffix}")).is_none());
        }
        let rt = fixture(TARGET,600.0,false);
        assert_eq!(rt.presented("rich-fixture-body-0-image").unwrap().0[3],203.0);
    }
}

impl Render<'_> {
    pub(super) fn embed(&mut self, key: &str, path: &str, title: &str, href: Option<&str>, children: &[Node]) -> El {
        let s = self.s;
        let t = s.preferences.theme();
        let mut body = col().key(format!("{key}-body")).w_full();
        let mut float = Float { width: s.thumbnails.embed_widths.get(key).copied().unwrap_or(406.0), remaining: 0.0 };
        if let Some(Node::Image { url, label, ratio, .. }) = children.iter().find(|n| matches!(n, Node::Image { thumbnail: true, .. })) {
            let id = format!("{key}-thumbnail");
            let (image, height) = attachments::proxy_card(s, &id, url, label, true, *ratio);
            float.remaining = height + 10.0;
            let thumb = linked(s, &format!("{id}-link"), label, href, image);
            let key = key.to_owned();
            let generation = s.generation;
            body = body.min_h(float.remaining).child(thumb.w(80.0).pin(None, Some(0.0), Some(0.0), None))
                .on_layout_tx(move |s: &mut State, [_, _, w, _], tx| {
                    if s.generation != generation || w <= 0.0 { return; }
                    let widths = &mut s.thumbnails.embed_widths;
                    if widths.len() < 256 || widths.contains_key(&key) {
                        let width = widths.entry(key.clone()).or_insert(406.0);
                        if (*width - w).abs() > 0.1 { *width = w; tx.request_poll(); }
                    }
                });
        }
        let strong = TextStyle::new(14.0, 600.0).lh(25.9);
        if !title.is_empty() {
            let heading = float.text(&format!("{key}-title"), title, strong, if href.is_some() { t.ink } else { t.text });
            body = body.child(linked(s, &format!("{key}-link"), title, href, heading));
        }
        let mut card = crate::accent_card::frame(key, 12.0, t.surface, t.accent).max_w(440.0).my(16.0).padding(17.0);
        let mut image = None;
        for (index, child) in children.iter().enumerate() {
            let child_path = format!("{path}-{index}");
            let id = format!("{key}-{index}");
            match child {
                Node::Image { thumbnail: true, .. } => continue,
                Node::Image { url, label, ratio, .. } => {
                    let id = format!("{key}-image");
                    let (picture, _) = attachments::proxy_card(s, &id, url, label, false, *ratio);
                    image = Some(linked(s, &format!("{id}-link"), label, href, picture).mt(12.0));
                }
                Node::Heading(value) => body = body.child(float.text(&id, value, strong, t.text)),
                Node::Text(value) if float.remaining > 0.0 && plain(value) => {
                    let style = if crate::responsive::small(s) { TextStyle::new(13.0,400.0).lh(24.05) }
                        else { TextStyle::new(14.0,400.0).lh(25.9) };
                    body = body.child(float.text(&id, value, style, t.muted).mb(16.0));
                    float.remaining = (float.remaining - 16.0).max(0.0);
                }
                _ => {
                    let mut block = self.node(child, &child_path);
                    if float.remaining > 0.0 {
                        block = col().w_full().pr(SIDE).min_h(float.remaining).child(block);
                        float.remaining = 0.0;
                    }
                    body = body.child(block);
                }
            }
        }
        card = card.child(body);
        if let Some(image) = image { card = card.child(image); }
        card
    }
}
