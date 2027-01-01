//! Presentation metadata shared by independently virtualized published-message rows.
//! Never collapse response chunks into a single giant row: message IDs remain
//! stable reveal/selection targets, including when a group crosses a page boundary.
use crate::{State, client::Message, shell};
use chrono::{DateTime, Local};
use rune::{Beat, El, Sequence, TextStyle, col, el, row, text};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role { Operator, Assistant, User }
pub fn operator(message: &Message) -> Option<bool> {
    if message.rich.from_published { return message.rich.operator; }
    if !message.bot { return None; }
    let line = message.body.lines().next()?;
    match line {
        "**ThreadDeck · local operator**" => Some(false),
        "**ThreadDeck · local operator · queued**" => Some(true), _ => None,
    }
}
pub fn role(message: &Message) -> Role {
    if operator(message).is_some() { Role::Operator } else if message.bot { Role::Assistant } else { Role::User }
}
pub fn body(message: &Message) -> &str {
    if operator(message).is_none() { return &message.body; }
    message.body.split_once('\n').map_or("", |(_, rest)| rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n')).unwrap_or(rest))
}
pub fn continues(previous: &Message, current: &Message) -> bool {
    // A display name is not an identity. Missing IDs must never merge authors.
    operator(current).is_none() && current.author_id.as_ref().is_some_and(|id| !id.is_empty() && previous.author_id.as_ref() == Some(id))
        && role(previous) == role(current)
}
pub fn group_start(messages: &[Message], mut index: usize) -> usize {
    while index > 0 && continues(&messages[index - 1], &messages[index]) { index -= 1; } index
}
pub fn group_end(messages: &[Message], mut index: usize) -> usize {
    while index + 1 < messages.len() && continues(&messages[index], &messages[index + 1]) { index += 1; } index
}
pub fn uses_profile(message: &Message, profile_id: Option<&str>) -> bool {
    role(message) == Role::Operator || (role(message) == Role::User && profile_id.is_some_and(|id| message.author_id.as_deref() == Some(id)))
}
pub fn timestamp(value: &str) -> (String, String) {
    let Ok(date) = DateTime::parse_from_rfc3339(value) else { return ("Unknown time".into(), "Timestamp unavailable".into()); };
    let date = date.with_timezone(&Local);
    let day = if date.date_naive() == Local::now().date_naive() { "Today".into() }
        else { date.format("%d/%m/%y").to_string() };
    let at = date.naive_local();
    (format!("{day} · {}", crate::regional::short_time(at)), crate::regional::date_time(at))
}
// src/chat/workspace.css: 4.6s ease-in-out, 0/15/28/52/68/84/100%.
const TILT: &[Beat] = &[
    Beat::new(0.0), Beat::new(0.69), Beat::new(1.288).rotate(-0.08726646), Beat::new(2.392).rotate(-0.08726646),
    Beat::new(3.128).rotate(0.06981317), Beat::new(3.864).rotate(0.06981317), Beat::new(4.6),
];
const READ: &[Beat] = &[
    Beat::new(0.0), Beat::new(0.6).translate(0.0, 1.0).rotate(-0.05236),
    Beat::new(1.56).translate(0.0, 1.0).rotate(-0.05236), Beat::new(2.4),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Expression { Ready, Thinking, Reading, Asleep, Sleeping }

pub fn expression(latest: bool, stale: bool, working: bool, extended: bool) -> Expression {
    if !latest { Expression::Ready }
    else if stale { Expression::Asleep }
    else if !working { Expression::Sleeping }
    else if extended { Expression::Reading }
    else { Expression::Thinking }
}

// Keep the one-shot nod separate from the breathing loop so Hush stays asleep.
fn sleeping_hush(s: &State, id: &str, size: f32) -> El {
    const CLOSE: &[Beat] = &[Beat::new(0.0), Beat::new(0.22), Beat::new(0.54).opacity(0.0)];
    const NOD: &[Beat] = &[
        Beat::new(0.0), Beat::new(0.2), Beat::new(0.74).translate(0.0, 2.0).rotate(-0.262).scale(0.96),
        Beat::new(1.0).translate(0.0, 1.0).rotate(-0.192),
    ];
    const BREATHE: &[Beat] = &[Beat::new(0.0), Beat::new(1.67).scale(1.04), Beat::new(3.8)];
    const DRIFT: &[Beat] = &[
        Beat::new(0.0).opacity(0.0).translate(-2.0, 2.0).scale(0.62),
        Beat::new(0.57).opacity(0.95).scale(0.72).rotate(-0.12),
        Beat::new(1.4).translate(1.0, -6.0).scale(0.85).rotate(0.09),
        Beat::new(2.2).translate(5.0, -11.0).opacity(0.85),
        Beat::new(2.96).translate(9.0, -16.0).opacity(0.0).scale(1.15).rotate(-0.16),
        Beat::new(3.8).opacity(0.0),
    ];
    let eyes = shell::icon(s, "Ready", size, rune::Color::WHITE).absolute(0.0, 0.0).sequence(Sequence::new(CLOSE));
    let face = shell::icon(s, "Asleep", size, rune::Color::WHITE).key(format!("hush-body-{id}"))
        .origin(0.5, 0.8).sequence(Sequence::new(NOD)).child(eyes);
    let mut slot = el().size(size, size).child(el().size(size, size).origin(0.5, 0.8)
        .sequence(Sequence::new(BREATHE).delay(1.0).repeating().fps(24.0)).child(face));
    for (delay, color) in [(0.65, "#ffb5c9"), (1.95, "#ffdbb2")] {
        slot = slot.child(text("Z").font(TextStyle::new(11.0, 700.0).lh(11.0)).color(crate::appearance::hex(color))
            .absolute(size - 8.0, -5.0).sequence(Sequence::new(DRIFT).delay(delay).repeating().fps(24.0)));
    }
    slot
}

fn hush(s: &State, id: &str, expression: Expression, size: f32) -> El {
    let (name, motion) = match expression {
        Expression::Ready => ("Ready", None),
        Expression::Thinking => ("Thinking", Some(TILT)),
        Expression::Reading => ("Reading", Some(READ)),
        Expression::Sleeping if s.window_visible && !s.transcript_reduced_motion.get() => return sleeping_hush(s, id, size),
        Expression::Asleep | Expression::Sleeping => ("Asleep", None),
    };
    let body = shell::icon(s, name, size, rune::Color::WHITE)
        .key(format!("hush-body-{id}")).origin(0.5, 0.8125);
    if let Some(beats) = motion { body.sequence(Sequence::new(beats).repeating()) } else { body }
}
pub fn avatar(s: &State, message: &Message, expression: Expression) -> El {
    let t = s.preferences.theme();
    let assistant = role(message) == Role::Assistant;
    let size = if crate::responsive::small(s) { 26.0 } else { 32.0 };
    let base = el().key(format!("message-avatar-{}", message.id)).size(size, size).center().a11y_hidden();
    if assistant {
        return base.child(hush(s, &message.id, expression, size));
    }
    let base = base.radius(size / 2.0).clip_rounded(size / 2.0);
    if uses_profile(message, s.identity.profile.as_ref().map(|p| p.id.as_str())) {
        if let Some(image) = s.identity.avatar.as_ref().filter(|image| image.size().is_some() && image.error().is_none()) {
            return base.key(format!("message-profile-avatar-{}", message.id)).pixels_fit(image.pixels(), rune::SurfaceFit::Fill);
        }
        if let Some(profile) = &s.identity.profile {
            let initials: String = profile.display_name.split_whitespace().take(2).filter_map(|word| word.chars().next()).flat_map(char::to_uppercase).collect();
            if !initials.is_empty() { return base.fill(t.row).child(text(initials).font(TextStyle::new(12.0, 400.0)).color(t.muted)); }
        }
    }
    let author = if role(message) == Role::Operator { "You" } else { &message.author };
    base.fill(t.row).child(text(author.chars().next().unwrap_or('?').to_uppercase().to_string()).font(TextStyle::new(12.0, 400.0)).color(t.muted))
}
pub fn author_font(s: &State) -> TextStyle {
    let size = if crate::responsive::small(s) { 13.0 } else { 14.0 };
    TextStyle::new(size, 700.0).lh(size * 1.55)
}
pub fn metadata(s: &State, first: &Message, working: bool) -> El {
    let t = s.preferences.theme(); let (time, full) = timestamp(&first.timestamp);
    let author = if role(first) == Role::Operator { "You" } else { &first.author };
    let small=crate::responsive::small(s);
    let mut meta = row().key(format!("message-meta-{}", first.id)).w_full().min_h(if small{26.0}else{32.0}).gap(10.0).center_y()
        .child(text(author).font(author_font(s)).color(t.text).min_w(0.0).shrink().truncate().help_when_truncated(author));
    meta = if working { meta.child(text("Working…").role("status").font(TextStyle::new(10.0, 400.0)).color(t.ink)) }
        else { meta.child(text(time).help(full).font(TextStyle::new(11.0, 500.0)).color(t.subtle)) };
    if operator(first) == Some(true) { meta = meta.child(text("Queued").font(TextStyle::new(10.0, 400.0)).color(t.subtle)); }
    col().w_full().child(meta).child(el().h(14.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn message(id: &str, author: Option<&str>, bot: bool, text: &str) -> Message {
        Message { id: id.into(), author_id: author.map(str::to_owned), author: "Same display name".into(), timestamp: "2026-12-10T12:34:56Z".into(), edited_at: None, body: text.into(), bot, attachments: vec![], rich: Default::default() }
    }
    #[test] fn continuations_keep_individual_ids_and_operator_boundaries() {
        let list = vec![message("1", Some("bot"), true, "First"), message("2", Some("bot"), true, "Second"),
            message("3", Some("bot"), true, "**ThreadDeck · local operator · queued**\n\nPrompt"),
            message("4", Some("bot"), true, "Response")];
        assert_eq!(group_start(&list, 1), 0); assert_eq!(group_end(&list, 0), 1);
        assert_eq!(group_start(&list, 2), 2); assert_eq!(group_start(&list, 3), 3);
        assert_eq!(body(&list[2]), "Prompt"); assert_eq!(operator(&list[2]), Some(true));
    }
    #[test] fn same_names_and_missing_ids_do_not_merge_or_borrow_profile() {
        let a = message("1", Some("a"), false, "Hello"); let b = message("2", Some("b"), false, "Hello");
        assert!(!continues(&a, &b)); assert!(!uses_profile(&b, Some("a")));
        assert!(uses_profile(&a, Some("a")));
        assert!(!continues(&message("3", None, true, "x"), &message("4", None, true, "y")));
    }
    #[test] fn operator_marker_is_bot_only_and_requires_an_exact_first_line() {
        assert_eq!(operator(&message("1", None, false, "**ThreadDeck · local operator**\nFake")), None);
        assert_eq!(operator(&message("1", None, true, "**ThreadDeck · local operator** extra\nFake")), None);
        assert_eq!(body(&message("1", None, true, "**ThreadDeck · local operator**\r\n\r\nPrompt")), "Prompt");
    }
    #[test] fn invalid_timestamps_have_an_honest_fallback() {
        assert_eq!(timestamp("bad").0, "Unknown time");
        let local = Local::now();
        let (label, detail) = timestamp(&local.to_rfc3339());
        assert_eq!(label, format!("Today · {}", crate::regional::short_time(local.naive_local())));
        assert_eq!(detail, crate::regional::date_time(local.naive_local()));
        assert_eq!(timestamp("2026-12-10T12:34:56Z"), timestamp("2026-12-10T09:34:56-03:00"));
    }
    #[test] fn only_the_live_response_changes_expression() {
        assert_eq!(expression(false, true, true, true), Expression::Ready);
        assert_eq!(expression(true, true, true, false), Expression::Asleep);
        assert_eq!(expression(true, false, true, false), Expression::Thinking);
        assert_eq!(expression(true, false, true, true), Expression::Reading);
        assert_eq!(expression(true, false, false, true), Expression::Sleeping);
        assert_eq!(expression(true, false, false, false), Expression::Sleeping);
        assert_eq!(expression(false, false, false, true), Expression::Ready);
    }
    #[test] fn sleeping_hush_settles_once_and_keeps_the_avatar_slot_fixed() {
        for reduced in [false, true] {
            let mut rt = rune::Runtime::new(crate::initial(), |s, cx| {
                s.transcript_reduced_motion.set(cx.is_reduced_motion());
                let reply = message("fixture", Some("bot"), true, "Reply");
                el().size(100.0, 100.0).center().child(avatar(s, &reply, Expression::Sleeping))
            }, (100.0, 100.0), rune::Env::new(true, 1.0));
            rt.set_system_reduced_motion(reduced); rt.frame(0.0);
            let slot = rt.presented("message-avatar-fixture").unwrap().0;
            for _ in 0..2 {
                for _ in 0..75 { rt.frame(1.0 / 60.0); }
                assert_eq!(rt.presented("message-avatar-fixture").unwrap().0, slot);
                let angle = rt.presented_pose("hush-body-fixture").unwrap().rotation();
                assert!((angle - if reduced { 0.0 } else { -0.192 }).abs() < 0.001, "reduced={reduced}, angle={angle}");
            }
        }
    }
    #[test] fn working_hush_uses_source_timing_and_reduced_motion_holds_calm_pose() {
        use rune::{Env, Runtime};
        for reduced in [false, true] {
            let mut rt = Runtime::new(crate::initial(), |s, _| {
                let reply = message("fixture", Some("bot"), true, "Reply");
                el().size(100.0, 100.0).center().child(avatar(s, &reply, Expression::Thinking))
            }, (100.0, 100.0), Env::new(true, 1.0));
            rt.set_system_reduced_motion(reduced); rt.frame(0.0);
            assert_eq!(rt.presented("hush-body-fixture").unwrap().0, rt.presented("message-avatar-fixture").unwrap().0);
            for _ in 0..90 { rt.frame(1.0 / 60.0); }
            let angle = rt.presented_pose("hush-body-fixture").unwrap().rotation();
            assert!((angle - if reduced { 0.0 } else { -0.08726646 }).abs() < 0.001, "reduced={reduced}, angle={angle}");
        }
    }
}
