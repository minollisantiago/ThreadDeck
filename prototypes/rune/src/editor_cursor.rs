//! A paint-only CodeMirror-style Vim cursor. The real editor retains focus,
//! selection, IME, scrolling and all model offsets.
use super::*;
use rune::text::{FontConfig, TextSystem};

#[derive(Clone, Copy, PartialEq)]
enum Shape { Block, Half, Replace }

fn position(s:&State, edit:&TextEdit)->Option<(usize,Shape)> {
    if !s.preferences.vim_enabled() || edit.is_composing() || edit.is_masked() {return None;}
    let thread=s.draft_key()?;
    let editor=s.composer.vim_editor.as_ref().filter(|(key,_)|key==thread).map(|(_,e)|e);
    let (label,at)=crate::vim_editor::Editor::native_visual(editor,edit);
    let shape=match label {
        "INSERT"=>return None,
        "REPLACE"=>Shape::Replace,
        "OPERATOR"=>Shape::Half,
        _=>Shape::Block,
    };
    Some((edit.display_index(at),shape))
}

#[derive(Default)]
pub(super) struct Blink { last:Option<(usize,Shape)>, next:f64, dim:bool }

// Only wake twice per cycle. Rune handles the opacity transition in paint.
pub fn poll(s:&mut State,now:f64,tx:&mut rune::Tx)->bool {
    let active=s.composer.expanded && s.window_visible && s.window_focused && !s.transcript_reduced_motion.get();
    let target=if active {s.draft_key().and_then(|k|s.composer.drafts.get(k))
        .filter(|d|d.text.focused).and_then(|d|position(s,&d.text))} else {None};
    let blink=&mut s.composer.editor_layout.blink;
    let previous=blink.dim;
    if blink.last!=target {blink.last=target;blink.next=now+0.6;blink.dim=false;}
    if target.is_some(){
        if now>=blink.next {blink.dim=!blink.dim;blink.next=now+0.6;}
        tx.wake_after(std::time::Duration::from_secs_f64(blink.next-now));
    }
    previous!=blink.dim
}

fn editor_fonts() -> TextSystem {
    TextSystem::with_config(FontConfig::new()
        .fonts(&[include_bytes!("../../../public/fonts/JetBrainsMono-Regular.woff2")])
        .families("JetBrains Mono","JetBrains Mono"))
}

/// Resolve screen motions using Rune's shaped rows and pixel coordinates.
/// The native input and the block cursor share this width and Markdown styling.
pub fn screen_target(source: &str, width: f32, at: usize, movement: &modalkit::prelude::MoveType, count: usize) -> Option<usize> {
    use modalkit::prelude::{MoveDir1D, MovePosition, MoveType};
    if source.is_empty() { return Some(0); }
    let p = prepared(source, width, true);
    let system = rune::runtime_slot(editor_fonts, None);
    let mut system = system.borrow_mut();
    system.begin_frame();
    let style = TextStyle::new(14.0,400.0).lh(26.6);
    let layout = system.layout_rich(source, &p.spans, style, 1.0, Some(width.max(1.0)));
    // A soft boundary belongs to the following row, as in cell(). Look up
    // the row directly without copying every line on each movement.
    let (mut here, mut end) = (0, layout.len());
    while here + 1 < end {
        let mid = (here + end) / 2;
        if layout.get(mid)?.text_range().start <= at { here = mid; } else { end = mid; }
    }
    let current = layout.get(here)?.text_range();
    let row = match movement {
        MoveType::ScreenLine(MoveDir1D::Previous) => here.saturating_sub(count),
        MoveType::ScreenLine(_) => here.saturating_add(count).min(layout.len()-1),
        _ => here,
    };
    let line = layout.get(row)?;
    let range = line.text_range();
    let start = range.start;
    let text = source.get(range)?.trim_end_matches(['\r','\n']);
    if text.is_empty() { return Some(start); }
    let last = start + text.char_indices().next_back()?.0;
    let x = match movement {
        MoveType::ScreenLinePos(MovePosition::Beginning) => return Some(start),
        MoveType::ScreenLinePos(MovePosition::End) => return Some(last),
        MoveType::ScreenFirstWord(_) => return Some(start + text.find(|c:char| !c.is_whitespace()).unwrap_or(0)),
        MoveType::ScreenLinePos(MovePosition::Middle) => width / 2.0,
        MoveType::ScreenLine(_) if row == here => return Some(at),
        MoveType::ScreenLine(_) if current.start == at => return Some(start),
        MoveType::ScreenLine(_) => {
            let end = at + source.get(at..)?.chars().next()?.len_utf8();
            rune::text::range_boxes(&layout, at, end, false).first()?.0.x0 as f32
        }
        _ => return None,
    };
    Some(rune::text::cursor_from_point(&layout, x, line.metrics().baseline).index().clamp(start, last))
}

fn cell(p:&Prepared,at:usize,style:TextStyle)->Option<(f32,f32,f32,char)> {
    let line=p.lines.get(p.lines.partition_point(|l|l.start<=at).checked_sub(1)?)?;
    let src=p.source[line.start..].split('\n').next()?;
    let pos=at-line.start;
    let ch=src.get(pos..)?.chars().next();
    let space=rune::text::measure(" ",&[],style,None).0.max(1.0);
    if src.is_empty(){return Some((0.0,line.y,space,' '));}
    let spans:Vec<_>=p.spans.iter().filter(|s|s.end as usize>line.start && (s.start as usize)<line.start+src.len()).map(|s|{
        let mut s=s.clone();s.start=s.start.saturating_sub(line.start as u32);
        s.end=(s.end-line.start as u32).min(src.len() as u32);s
    }).collect();
    // Shape only the cursor's logical line, with the same font and wrap width
    // as the input. Counting bytes/columns drifts on soft wraps and wide glyphs.
    let system=rune::runtime_slot(editor_fonts,None);
    let mut system=system.borrow_mut();
    system.begin_frame();
    let layout=system.layout_rich(src,&spans,style,1.0,Some(p.width.max(1.0)));
    let (a,b)=if let Some(c)=ch {(pos,pos+c.len_utf8())}else{(src.char_indices().next_back()?.0,pos)};
    let (rect,_)=rune::text::range_boxes(&layout,a,b,false).into_iter().next()?;
    let (x,w)=if ch.is_none(){(rect.x1,space)}else{(rect.x0,(rect.x1-rect.x0).max(1.0) as f32)};
    Some((x as f32,line.y+rect.y0 as f32,w,ch.unwrap_or(' ')))
}

pub(super) fn view(s:&State,edit:&TextEdit,p:&Prepared,style:TextStyle)->Option<(f32,f32,El)> {
    let (at,shape)=position(s,edit)?;
    let (x,y,w,ch)=cell(p,at,style)?;
    let (key,h)=match shape {Shape::Block=>("vim-cursor-block",18.0),Shape::Half=>("vim-cursor-half",9.0),Shape::Replace=>("vim-cursor-replace",3.6)};
    let color=appearance::hex("#ff9696");
    let focused=edit.focused && s.window_focused;
    let mut block=el().key(key).size(w,h).inert().a11y_hidden().frame_motion(rune::Anim::INSTANT);
    if focused {
        let blink=&s.composer.editor_layout.blink;
        let dim=blink.dim && blink.last==Some((at,shape)) && !s.transcript_reduced_motion.get();
        block=block.fill(color).opacity(if dim{0.12}else{1.0})
            .opacity_motion(if dim {rune::Curve::tween(0.18,rune::Easing::cubic(0.4,0.0,0.2,1.0)).into()}else{rune::Anim::INSTANT});
        if shape==Shape::Block && !ch.is_whitespace() {
            block=block.child(text(ch.to_string()).font(style).color(appearance::hex("#212128")).absolute(0.0,-4.3).unselectable());
        }
    } else {block=block.border(1.0,color);}
    Some((x,y+4.3+18.0-h,block))
}
