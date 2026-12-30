//! Display-only expanded-editor chrome. Reuse Rune's source-layout engine for
//! wrapped gutters; never insert line numbers/markup into the actual TextEdit.
use crate::{State,appearance};
use rune::{El,Span,TextEdit,TextStyle,TextHighlight,ScrollSpec,col,el,row,text};
use std::{borrow::Cow,rc::Rc};
#[path="editor_folds.rs"] mod folds;
#[path="editor_cursor.rs"] mod cursor;
pub use cursor::{poll,screen_target};

#[path="editor_pairs.rs"] mod pairs;
pub struct Layout{pub wrap_width:f32,pub height:f32,pub completion:Option<(String,usize)>,pub pairs:pairs::Pairs,blink:cursor::Blink}

// CodeMirror checks the character before an empty caret first. Scan only
// nearby source, never the rendered gutter or an IME's temporary display.
fn brackets(source: &str, caret: usize) -> Option<(usize, Option<usize>, bool)> {
    let bytes = source.as_bytes();
    let kind = |b| b"()[]{}".iter().position(|&c| c == b);
    let (start, left) = [caret.checked_sub(1), Some(caret)].into_iter().flatten()
        .find_map(|pos| Some((pos, kind(*bytes.get(pos)?)?)))?;
    let forward = left % 2 == 0;
    let mut depth = 1;
    let mut distance = 0;
    let scan = |pos, ch: char| {
        distance += ch.len_utf16();
        if distance > 10_000 { return Some(None); }
        if ch.is_ascii() && let Some(right) = kind(ch as u8) {
            if (right % 2 == 0) == forward { depth += 1; }
            else {
                depth -= 1;
                if depth == 0 { return Some(Some((start, Some(pos), left / 2 == right / 2))); }
            }
        }
        None
    };
    let mut scan = scan;
    let hit = if forward {
        source[start+1..].char_indices().find_map(|(i,c)| scan(start+1+i,c))
    } else { source[..start].char_indices().rev().find_map(|(i,c)| scan(i,c)) };
    hit.unwrap_or(Some((start, None, false)))
}

pub fn bracket_highlights(edit: &TextEdit) -> Vec<TextHighlight> {
    if edit.is_composing() || edit.is_masked() || edit.has_display_transforms() { return vec![]; }
    let mut marks = vec![];
    for caret in edit.carets().iter().take(32) {
        if caret.anchor != caret.focus { continue; }
        let Some((start, end, matched)) = brackets(&edit.text, caret.focus) else { continue; };
        let (name, color) = if matched { ("match", appearance::hex("#328c8252")) }
                            else { ("mismatch", appearance::hex("#bb555544")) };
        for pos in [Some(start), end].into_iter().flatten() {
            marks.push(TextHighlight::new(pos..pos+1,color).pad(0.0).vpad(0.0).radius(0.0)
                .key(format!("editor-bracket-{name}-{}", marks.len())));
        }
    }
    marks
}
impl Default for Layout{fn default()->Self{Self{wrap_width:600.0,height:300.0,completion:None,pairs:Default::default(),blink:Default::default()}}}
struct SourceLine{start:usize,y:f32,height:f32}
struct Prepared{source:String,width:f32,decorated:bool,lines:Vec<SourceLine>,numbers:String,spans:Vec<Span>,strikes:Vec<(usize,usize,Option<rune::Color>)>}
fn decorations(source:&str)->(Vec<Span>,Vec<(usize,usize,Option<rune::Color>)>){
    use pulldown_cmark::{Event,Options,Parser,Tag};
    let end=source.floor_char_boundary(source.len().min(128*1024));let mut spans=vec![];let mut strikes=vec![];
    for(event,range)in Parser::new_ext(&source[..end],Options::ENABLE_STRIKETHROUGH).into_offset_iter().take(32768){
        let span=match event{
            Event::Start(Tag::Heading{..})=>Some(Span::new(range.start,range.end).weight(700.0).underline(rune::Color::WHITE)),
            Event::Start(Tag::Strong)=>Some(Span::new(range.start,range.end).weight(700.0)),
            Event::Start(Tag::Emphasis)=>Some(Span::new(range.start,range.end).italic()),
            Event::Code(_)|Event::Start(Tag::CodeBlock(_))=>Some(Span::new(range.start,range.end).color(appearance::hex("#116644"))),
            Event::Start(Tag::BlockQuote(_)|Tag::Item)=>{
                let raw=&source[range.clone()];
                let n=raw.bytes().take_while(|b| matches!(b,b'>'|b'-'|b'+'|b'*'|b'0'..=b'9'|b'.'|b')')).count();
                (n>0).then(||Span::new(range.start,range.start+n).color(appearance::hex("#994400")))
            },
            Event::Start(Tag::Link{dest_url,..})=>{
                if !dest_url.is_empty(){if let Some(at)=source[range.clone()].rfind(dest_url.as_ref()){spans.push(Span::new(range.start+at,range.start+at+dest_url.len()).color(appearance::hex("#221199")));}}
                Some(Span::new(range.start,range.end).underline(rune::Color::WHITE))
            },
            Event::Start(Tag::Strikethrough)=>{strikes.push((range.start,range.end,None));None},
            Event::Rule=>Some(Span::new(range.start,range.end).color(appearance::hex("#221199"))),
            Event::Html(_)|Event::InlineHtml(_)=>Some(Span::new(range.start,range.end).color(appearance::hex("#994400"))),
            _=>None,
        };
        if let Some(span)=span{spans.push(span);}
    }(spans,strikes)
}
fn prepared(source:&str,width:f32,decorated:bool)->Rc<Prepared>{
    let slot=rune::runtime_slot(||None::<Rc<Prepared>>,None);
    let mut slot=slot.borrow_mut();
    if let Some(cached)=slot.as_ref().filter(|p|p.source==source&&p.decorated==decorated&&(p.width-width).abs()<0.1){return cached.clone();}
    let value=Rc::new(prepare(source,width,decorated));*slot=Some(value.clone());value
}
fn prepare(source:&str,width:f32,decorated:bool)->Prepared{
    let style=TextStyle::new(14.0,400.0).lh(26.6).mono();
    let(spans,strikes)=if decorated{decorations(source)}else{(vec![],vec![])};
    let mut ordered:Vec<_>=spans.iter().collect();ordered.sort_by_key(|s|s.start);
    let mut next_span=0;let mut overlapping:Vec<&Span>=vec![];
    let mut numbers=String::new();let mut lines=vec![];let mut start=0;let mut y=0.0;
    for(index,line)in source.split('\n').enumerate(){
        let end=start+line.len();
        overlapping.retain(|s|s.end as usize>start);
        while next_span<ordered.len()&&(ordered[next_span].start as usize)<end{let span=ordered[next_span];if span.end as usize>start{overlapping.push(span);}next_span+=1;}
        let local:Vec<_>=overlapping.iter().map(|s|{let mut s=(*s).clone();s.start=s.start.saturating_sub(start as u32);s.end=(s.end as usize).min(end).saturating_sub(start)as u32;s}).collect();
        let height=rune::text::measure(line,&local,style,Some(width.max(1.0))).1.max(26.6);
        let rows=(height/26.6).round().max(1.0)as usize;
        lines.push(SourceLine{start,y,height:rows as f32*26.6});y+=rows as f32*26.6;
        if index>0{numbers.push('\n');}numbers.push_str(&(index+1).to_string());
        for _ in 1..rows{numbers.push('\n');}start=end+1;
    }
    Prepared{source:source.into(),width,decorated,lines,numbers,spans,strikes}
}
fn display(edit:&TextEdit)->(Cow<'_,str>,usize){
    if !edit.has_display_transforms()&&edit.preedit().is_none()&&!edit.is_masked(){return(Cow::Borrowed(&edit.text),edit.focus.min(edit.text.len()));}
    let(value,pre)=edit.display();let caret=pre.map_or(edit.display_index(edit.focus),|(start,end)|start+edit.preedit().and_then(|(_,cursor)|cursor.map(|(_,b)|b)).unwrap_or(end-start).min(end-start));
    (Cow::Owned(value),caret)
}
pub fn expanded(s:&State,edit:&TextEdit,field:El)->El{
    let t=s.preferences.theme();let style=TextStyle::new(14.0,400.0).lh(26.6).mono();
    let(display,caret)=display(edit);let prepared=prepared(&display,s.composer.editor_layout.wrap_width,edit.preedit().is_none());
    let line=prepared.lines.iter().rev().find(|line|line.start<=caret);
    let digits=(prepared.lines.len().max(1).ilog10()+1)as usize;
    let gutter_width=rune::text::measure(&"8".repeat(digits.max(2)),&[],style,None).0+12.0;
    let active=edit.anchor==edit.focus;
    let numbers=folds::numbers(edit,&prepared.numbers);
    let mut gutter=col().key("editor-line-gutter").w(gutter_width).min_w(gutter_width).py(20.0).pr(6.0).min_h(s.composer.editor_layout.height).a11y_hidden()
        .child(text(numbers.as_ref()).key("editor-line-numbers").font(style).color(t.subtle).align(rune::Align::End).w_full().unselectable());
    if active{if let Some(line)=line{gutter=gutter.child(el().key("editor-gutter-active").absolute(0.0,20.0+line.y).w_full().h(line.height).fill(t.row.alpha(0.35)).a11y_hidden());}}
    let mut spans=prepared.spans.clone();
    for span in &mut spans{
        if span.underline.is_some(){span.underline=Some(t.text);}
        if s.preferences.mode==appearance::Mode::Dark && let Some(color)=span.color {
            span.color=Some(appearance::mix(color,rune::Color::WHITE,0.36));
        }
    }
    let cursor=cursor::view(s,edit,&prepared,style);
    let ink=if cursor.is_some(){rune::Color::TRANSPARENT}else{t.accent};
    let field=field.px(4.0).py(20.0).grow(1.0).min_w(0.0).min_h(s.composer.editor_layout.height).reveal_caret_on_focus(true).spans(spans).strikes(prepared.strikes.clone()).caret_color(ink).caret_blink(cursor.is_none()).selection_color(t.accent.alpha(0.18))
        .on_layout_tx(|s:&mut State,[_,_,w,_],tx|{let width=(w-8.0).max(1.0);if (s.composer.editor_layout.wrap_width-width).abs()>0.1{s.composer.editor_layout.wrap_width=width;tx.request_poll();}});
    let controls=folds::controls(s,edit,&prepared);
    let fold_width=if controls.is_some(){18.0}else{0.0};
    let mut content=row().key("expanded-editor-content").w_full().px(12.0).items_start().child(gutter);
    if let Some(controls)=controls {content=content.child(controls);}
    content=content.child(field);
    if let Some((x,y,block))=cursor {content=content.child(block.absolute(16.0+gutter_width+fold_width+x,20.0+y));}
    // Keep the field's ancestor path stable throughout a drag. Removing the
    // whole wrapper on the first selected character drops Rune's input capture.
    let mut layer=el().w_full();
    if let Some(line)=line.filter(|_|active){
        layer=layer.child(el().key("editor-active-line").absolute(12.0+gutter_width+fold_width,20.0+line.y).w(s.composer.editor_layout.wrap_width+8.0).h(line.height).fill(t.row.alpha(0.35)).a11y_hidden());
    }
    col().key("composer-grow").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default())
        .on_layout_tx(|s:&mut State,[_,_,_,h],tx|{if(s.composer.editor_layout.height-h).abs()>0.1{s.composer.editor_layout.height=h.max(0.0);tx.request_poll();}}).child(layer.child(content))
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn adjacent_brackets_use_utf8_offsets_and_ignore_selection(){
        let src="é[文\n(x)]{}";
        assert_eq!(brackets(src,2),Some((2,Some(10),true)));
        assert_eq!(brackets(src,11),Some((10,Some(2),true)));
        assert_eq!(brackets("{]",0),Some((0,Some(1),false)));
        assert_eq!(brackets("(🦀",1),Some((0,None,false)));
        assert_eq!(brackets(&format!("({})","x".repeat(10_000)),0),None);
        let mut edit=TextEdit::new(src); edit.set_carets(rune::Caret::selection(0,2),vec![]);
        assert!(bracket_highlights(&edit).is_empty());
    }
    #[test]fn markdown_decorations_are_bounded_and_leave_authored_bytes_untouched(){
        let source="# Heading\n\n**bold café** and *italic* [link](https://example.com)";
        let(spans,_)=decorations(source);assert!(spans.iter().any(|s|s.weight==Some(700.0)));assert!(spans.iter().any(|s|s.italic));assert!(spans.iter().any(|s|s.underline.is_some()));
        assert!(spans.iter().all(|s|source.is_char_boundary(s.start as usize)&&source.is_char_boundary(s.end as usize)));
        let big="*test*\n".repeat(50000);assert!(decorations(&big).0.iter().all(|s|s.end as usize<=128*1024));
    }
    #[test]fn literal_code_is_not_reinterpreted_as_markdown(){
        let code=decorations("`**literal**`\n\n```\n*literal*\n```\n").0;
        assert_eq!(code.len(),2);
        assert!(code.iter().all(|span|span.color.is_some() && span.weight.is_none() && !span.italic));
        let(_,strikes)=decorations("~~retired café~~");assert_eq!(strikes,vec![(0,17,None)]);
    }
    #[test]fn gutter_tracks_styled_wraps_empty_lines_and_trailing_newline(){
        let source=format!("**{}**\n\nlast\n","café words ".repeat(20));
        let layout=prepare(&source,120.0,true);
        assert_eq!(layout.lines.len(),4);assert!(layout.lines[0].height>26.6);
        assert!((layout.lines[1].y-layout.lines[0].height).abs()<0.01);
        assert_eq!(layout.lines[3].height,26.6);
        assert_eq!(layout.numbers.lines().filter(|s|!s.is_empty()).collect::<Vec<_>>(),vec!["1","2","3","4"]);
        let empty=prepare("",120.0,true);assert_eq!(empty.numbers,"1");assert_eq!(empty.lines[0].height,26.6);
    }
}
