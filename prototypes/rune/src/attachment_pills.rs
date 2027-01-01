//! Staged attachments are one fixed-height row in both composer modes.
use super::*;
use crate::composer::File;
use rune::{Align, ScrollSpec, SurfaceFit};
use std::{collections::HashMap, time::{Duration, Instant}};
#[path="outgoing_media.rs"] pub mod outgoing;

struct Undo { owner: String, files: Vec<File>, until: Instant }

#[derive(Default)]
pub struct Pills {
    pub outgoing: outgoing::Media,
    pub cache: Option<ImageCache>,
    images: HashMap<String, Image>,
    pub screenshots: HashMap<String, std::sync::Arc<Vec<u8>>>,
    decoding: Vec<String>,
    width: f32,
    resized: bool,
    manager: Option<String>,
    hovered: Option<(String, String)>,
    undo: Option<Undo>,
}

impl Pills {
    pub fn load(&mut self, id: &str, bytes: Vec<u8>) {
        if let Some(cache) = &self.cache {
            self.images.insert(id.into(), cache.load_scaled(bytes, 320.0, 1.0));
            self.decoding.push(id.into());
        }
    }
    pub fn can_undo(&self, key: &str) -> bool {
        self.undo.as_ref().is_some_and(|u| u.owner == key && Instant::now() < u.until)
    }
    fn image(&self, file: &File) -> Option<&Image> {
        self.images.get(&file.id).filter(|i| i.size().is_some() && i.error().is_none())
    }
}

pub fn poll_pills(s: &mut State, tx: &mut Tx) -> bool {
    let owner = s.draft_key().cloned();
    let drafts = &s.composer.drafts;
    let current = owner.as_ref().and_then(|key| drafts.get(key));
    let pills = &mut s.composer.pills;
    let mut changed = std::mem::take(&mut pills.resized);
    if let Some(undo) = &pills.undo {
        if owner.as_ref() != Some(&undo.owner) || current.is_none_or(|d| !d.files.is_empty()) || Instant::now() >= undo.until {
            pills.undo = None;
            changed = true;
        } else { tx.wake_after(undo.until.saturating_duration_since(Instant::now())); }
    }
    if pills.manager != owner || current.is_none_or(|d| d.files.is_empty()) {
        changed |= pills.manager.take().is_some();
    }
    if pills.hovered.as_ref().is_some_and(|(id, _)| current.is_none_or(|d| !d.files.iter().any(|f| &f.id == id))) {
        pills.hovered = None;
        changed = true;
    }
    // Keep local media through the handoff from draft to visible outgoing row.
    // Neither decoded pixels nor recording samples enter the delivery journal.
    let outgoing = &s.composer.outgoing;
    let visible = |item: &crate::composer::Outgoing| !outgoing::published(item, &s.messages);
    let retain = |id: &String| drafts.values().any(|d| d.files.iter().any(|f| &f.id == id))
        || pills.undo.as_ref().is_some_and(|u| u.files.iter().any(|f| &f.id == id))
        || outgoing.iter().any(|o| o.files.iter().any(|f| &f.id == id) && visible(o));
    pills.images.retain(|id, _| retain(id));
    pills.screenshots.retain(|id, _| retain(id));
    pills.outgoing.recordings.retain(|id, _| retain(id));
    changed |= pills.outgoing.dismiss_stale(|id| outgoing.iter().any(|item| item.id == id && Some(&item.thread) == owner.as_ref() && visible(item)));
    pills.decoding.retain(|id| {
        let pending = pills.images.get(id).is_some_and(|i| i.size().is_none() && i.error().is_none());
        changed |= !pending;
        pending
    });
    changed
}

fn capacity(width: f32, count: usize, editable: bool) -> usize {
    if count < 2 { return count; }
    let action = 48.0 + 8.0; // overflow and trash have the same width and gap
    let space = width + 8.0 - if editable { action } else { 0.0 };
    if count <= 4 && count as f32 * 164.0 <= space { return count; }
    (((space - action) / 164.0) as usize).clamp(1, 4).min(count)
}

fn blocked(s: &State) -> bool {
    s.composer.uploading || s.composer.recording.pending() || s.composer.upload_journal_blocked()
}

fn clear(s: &mut State, tx: &mut Tx) {
    let Some(owner) = s.draft_key().cloned() else { return };
    if blocked(s) { return; }
    let Some(draft) = s.composer.drafts.get(&owner) else { return };
    let ids: Vec<_> = draft.files.iter().map(|f| f.id.clone()).collect();
    if ids.len() < 2 || !ids.iter().all(|id| crate::upload_refs::removed(s, id)) { return; }
    let files = std::mem::take(&mut s.composer.drafts.get_mut(&owner).unwrap().files);
    let duration = Duration::from_secs(10);
    s.composer.pills.undo = Some(Undo { owner, files, until: Instant::now() + duration });
    tx.wake_after(duration);
}

fn restore(s: &mut State) {
    let Some(key) = s.draft_key().cloned() else { return };
    if blocked(s) || !s.composer.pills.can_undo(&key) { return; }
    if let Some(draft) = s.composer.drafts.get_mut(&key) && draft.files.is_empty()
        && let Some(undo) = s.composer.pills.undo.take() {
        draft.files = undo.files;
        s.upload_refs.refresh();
    }
}

fn button(s: &State, key: &str, label: &str) -> El {
    let t = s.preferences.theme();
    row().key(key).role("button").label(label).focusable(true).h(38.0).px(6.0).gap(4.0).center()
        .radius(20.0).hover_fill(t.hover).focus_ring(2.0, 2.0, t.ink)
}

fn open(s: &mut State) {
    s.composer.pills.hovered = None;
    s.composer.pills.manager = s.draft_key().cloned();
}

pub fn staged(s: &State) -> El {
    let Some(draft) = s.draft_key().and_then(|key| s.composer.drafts.get(key)) else { return el() };
    let t = s.preferences.theme();
    let count = draft.files.len();
    let width = s.composer.pills.width;
    let mut strip = row().key("composer-staged-files").w_full().px(14.0).py(8.0).h(54.0).min_h(54.0).gap(8.0).center_y()
        .on_layout_tx(|s: &mut State, [_, _, w, _], tx| {
            let width = (w - 28.0).max(0.0);
            if (width - s.composer.pills.width).abs() > 0.1 {
                s.composer.pills.width = width;
                s.composer.pills.resized = true;
                tx.request_poll();
            }
        });
    if count == 0 {
        return strip.child(button(s,"undo-attachments","Undo").disabled(blocked(s))
            .fill(t.row).px(15.0).gap(8.0)
            .child(icon("RotateCcw",15.0,t.text))
            .child(text("Undo").font(font(11.0,400.0)).color(t.text)).on_press(restore));
    }
    let visible = capacity(width, count, true);
    let action_width = if width <= 270.0 { 38.0 } else { 48.0 };
    for file in draft.files.iter().take(visible) { strip = strip.child(item(s, file, false)); }
    if visible < count {
        strip = strip.child(button(s,"more-attachments",&format!("Manage attachments, {} more",count-visible))
            .w(action_width).fill(t.row)
            .child(text(format!("+{}",count-visible)).font(font(11.0,500.0)).color(t.text)).on_press(open));
    }
    if count > 1 {
        strip = strip.child(button(s,"clear-attachments","Remove all attachments").disabled(blocked(s))
            .w(action_width).fill(t.row).hover_group().hover_fill(appearance::mix(t.accent,t.surface,0.14))
            .help(format!("Remove all {count} attachments")).help_side(Side::Top).help_delay(0.35)
            .child(icon("Trash2",16.0,t.muted).group_color(t.ink)).on_press(clear));
    }
    strip
}

fn item(s: &State, file: &File, detailed: bool) -> El {
    let t = s.preferences.theme();
    let scope = if detailed { "manager" } else { "staged" };
    let key = format!("{scope}-label-{}",file.id);
    let id = file.id.clone();
    let mut thumb = el().size(30.0,30.0).min_w(30.0).radius(15.0).fill(t.surface).center();
    thumb = if !file.available { thumb.child(icon("CircleAlert",16.0,t.warning)).help("Reattach this file after reload") }
        else if let Some(image) = s.composer.pills.image(file) { thumb.pixels_fit(image.pixels(),SurfaceFit::Fit) }
        else { thumb.child(icon(file_icon(&file.name,false),16.0,t.ink)) };
    let mut title = row().key(&key).min_w(0.0).grow(1.0).center_y().gap(7.0).focusable(true).focus_ring(2.0,2.0,t.ink)
        .child(thumb).child(text(&file.name).font(font(11.0,500.0)).color(t.text).min_w(0.0).shrink().truncate())
        .on_hover_change(move |s: &mut State, inside, _| {
            if inside { s.composer.pills.hovered = Some((id.clone(),key.clone())); }
            else if s.composer.pills.hovered.as_ref().is_some_and(|(_,anchor)| anchor == &key) { s.composer.pills.hovered = None; }
        });
    let mut pill = row().key(format!("{scope}-{}",file.id)).role("group").label(&file.name).min_w(0.0).center_y().padding(4.0).gap(2.0);
    if detailed {
        pill = pill.w_full().h(44.0).min_h(44.0).radius(8.0).hover_fill(t.row);
        title = title.child(text(size_label(file.size)).font(font(10.0,400.0)).color(t.subtle));
    } else {
        pill = pill.w(156.0).shrink().h(38.0).radius(20.0).fill(t.row);
        title = title.role("button").label(&file.name).on_press(open);
    }
    pill = pill.child(title);
    if file.audio_prompt || (s.controls.supports("audio-prompt") && crate::audio_prompt::supported(&file.name)) {
        let id = file.id.clone();
        let disabled = s.draft_key().is_none_or(|key|s.composer.blocked(key)||s.draft_store.problem(key).is_some()) || s.composer_stale();
        let mut toggle = row().key(format!("{scope}-audio-prompt-{id}")).role("checkbox").label(format!("Audio prompt: {}",file.name))
            .help("Audio prompt").checked(file.audio_prompt).focusable(true).disabled(disabled).min_w(24.0).h(28.0).center().gap(4.0).focus_ring(2.0,2.0,t.ink)
            .child(el().size(13.0,13.0).center().radius(2.0).fill(if file.audio_prompt { t.accent } else { t.surface }).border(1.0,t.rule)
                .child(if file.audio_prompt {icon("Check",10.0,t.ground)} else {el()}));
        if detailed { toggle = toggle.child(text("Audio prompt").font(font(11.0,400.0)).color(t.text)); }
        pill = pill.child(toggle.on_press(move |s: &mut State| crate::audio_prompt::toggle(s,&id)));
    }
    let id = file.id.clone();
    pill.child(action(s,format!("{scope}-remove-{id}"),format!("Remove {}",file.name),"X",blocked(s),move |s,_| {
        let Some(key) = s.draft_key().cloned() else { return };
        if !blocked(s) && crate::upload_refs::removed(s,&id) && let Some(draft) = s.composer.drafts.get_mut(&key) {
            draft.files.retain(|f| f.id != id);
            s.composer.pills.hovered = None;
            if draft.files.is_empty() { s.composer.pills.manager = None; }
        }
    }).help("Remove attachment"))
}

pub fn pill_overlay(s: &State) -> Option<El> {
    let key = s.draft_key()?;
    let files = &s.composer.drafts.get(key)?.files;
    let pills = &s.composer.pills;
    let t = s.preferences.theme();
    let mut preview = None;
    if let Some((id,anchor)) = &pills.hovered && let Some(file) = files.iter().find(|f| &f.id == id) {
        let mut tip = col().key("attachment-hover").role("tooltip").w(288.0).padding(10.0).gap(6.0).radius(10.0).fill(t.surface).border(1.0,t.rule)
            .anchored_fit(anchor,Side::Top,Align::Start,8.0).anchored_margin(10.0);
        if let Some(image) = pills.image(file) { tip = tip.child(el().w_full().h(168.0).pixels_fit(image.pixels(),SurfaceFit::Fit)); }
        preview = Some(tip.child(text(&file.name).font(font(11.0,400.0)).color(t.text).w_full().wrap())
            .child(text(if file.available {size_label(file.size)} else {"Reattach after reload".into()}).font(font(10.0,400.0)).color(t.subtle)));
    }
    if pills.manager.as_ref() != Some(key) || files.is_empty() { return preview; }
    let close = |s: &mut State, _: &mut Tx| { s.composer.pills.manager = None; s.composer.pills.hovered = None; };
    let mut list = col().key("attachment-list").w_full().max_h(300.0).scroll(ScrollSpec::default());
    for file in files { list = list.child(item(s,file,true)); }
    let mut dialog = col().key("attachment-manager").role("dialog").label("Manage attachments").w(460.0).padding(10.0).gap(6.0).radius(14.0)
        .fill(t.surface).border(1.0,t.rule).shadow(12.0,32.0,rune::Color::BLACK.alpha(0.3))
        .anchored_fit("composer-staged-files",Side::Top,Align::End,8.0).anchored_margin(10.0)
        .focus_return(format!("composer-{key}")).modal_tx(true,close)
        .on_mount(|_: &mut State,tx: &mut Tx| tx.focus("close-attachments",true))
        .child(row().w_full().center_y().child(text(format!("Attachments · {}",files.len())).font(font(12.0,500.0)).color(t.text).grow(1.0))
            .child(action(s,"close-attachments".into(),"Close attachments".into(),"X",false,close))).child(list);
    if let Some(tip) = preview { dialog = dialog.child(tip); }
    Some(dialog)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn click(rt: &mut rune::Runtime<State>, key: &str) {
        let (x,y) = rt.find(key).unwrap_or_else(|| panic!("Missing control: {key}"));
        rt.pointer_down(x,y);
        rt.pointer_up(x,y);
        rt.frame(0.0);
    }
    #[test]
    fn manager_and_undo_preserve_prompt_and_remaining_files() {
        let mut s = crate::initial();
        s.demo = true;
        s.busy = false;
        s.port = 0;
        let owner = "100000000000000001";
        s.thread = Some(owner.into());
        s.composer = crate::composer::Composer::new(true);
        s.draft_store = crate::draft_store::Store::new(true);
        let draft = s.composer.drafts.entry(owner.into()).or_default();
        draft.text = rune::TextEdit::new("Keep this prompt");
        draft.files = (0..10).map(|i| File { id: i.to_string(), name: format!("{i}.png"), size: Some(123), available: true, audio_prompt: false }).collect();
        // Demo mode isolates upload references from the user's on-disk store.
        let mut rt = rune::Runtime::new(s,|s,_| {
            let mut root = col().w_full().h_full().justify_end().child(staged(s));
            if let Some(layer) = pill_overlay(s) { root = root.child(layer); }
            root
        },(860.0,740.0),rune::Env::new(true,1.0));
        rt.frame(0.0);
        rt.frame(0.0);
        click(&mut rt,"more-attachments");
        click(&mut rt,"manager-remove-0");
        click(&mut rt,"close-attachments");
        click(&mut rt,"clear-attachments");
        assert!(rt.state.composer.drafts[owner].files.is_empty());
        click(&mut rt,"undo-attachments");
        let draft = &rt.state.composer.drafts[owner];
        assert_eq!(draft.text.text,"Keep this prompt");
        assert_eq!(draft.files.len(),9);
        assert_eq!(draft.files[0].id,"1");
    }
    #[test]
    fn overflow_reserves_controls_before_showing_files() {
        assert_eq!(capacity(832.0, 10, true), 4);
        assert_eq!(capacity(832.0, 2, true), 2);
        assert_eq!(capacity(260.0, 10, true), 1);
        assert_eq!(capacity(2000.0, 10, true), 4);
        assert_eq!(capacity(720.0, 5, false), 4);
    }
}
