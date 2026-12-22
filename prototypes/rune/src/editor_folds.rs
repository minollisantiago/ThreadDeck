//! Fold ranges always use model offsets. Rune paints the ellipsis and maps
//! pointer hits back to the original draft, including when lines wrap.
use super::*;
use std::ops::Range;
use pulldown_cmark::{Parser,Event,Tag};

fn regions(source:&str)->Vec<Range<usize>> {
    if source.len()>128*1024 {return vec![];}
    let mut headings=vec![];
    let mut regions=vec![];
    let mut add=|start:usize,end:usize| {
        let end=source[..end].trim_end_matches(['\n','\r']).len();
        if start<end && let Some(n)=source[start..end].find('\n') {regions.push(start+n..end);}
    };
    for (event,r) in Parser::new(source).into_offset_iter().take(32768) {
        match event {
            Event::Start(Tag::Heading{level,..})=>{
                while headings.last().is_some_and(|&(prev,_)|prev>=level) {
                    add(headings.pop().unwrap().1,r.start);
                }
                headings.push((level,r.start));
            }
            Event::Start(Tag::CodeBlock(_)|Tag::BlockQuote(_)|Tag::Paragraph|Tag::Item)=>add(r.start,r.end),
            _=>{}
        }
    }
    for (_,start) in headings {add(start,source.len());}
    regions.sort_by_key(|r|(r.start,std::cmp::Reverse(r.end)));
    regions.dedup_by_key(|r|r.start);
    regions
}

fn toggle(edit:&mut TextEdit,range:Range<usize>) {
    if edit.is_composing() || range.end>edit.text.len() {return;}
    let mut folds=edit.replacements().to_vec();
    if let Some(i)=folds.iter().position(|(r,_)|r.start==range.start) {folds.remove(i);}
    else {
        folds.retain(|(r,_)|r.end<=range.start || range.end<=r.start);
        if edit.carets().iter().any(|c|range.contains(&c.anchor)||range.contains(&c.focus)) {edit.set_caret(range.start);}
        folds.push((range," …".into()));
    }
    edit.set_replacements(folds);
}

pub(super) fn numbers<'a>(edit:&TextEdit,numbers:&'a str)->Cow<'a,str> {
    if !edit.has_replacements(){return Cow::Borrowed(numbers);}
    let mut folds=edit.replacements().iter().peekable();
    let mut offset=0;
    let mut lines=vec![1];
    for (i,(idx,_)) in edit.text.match_indices('\n').enumerate() {
        while folds.peek().is_some_and(|(r,_)|r.end<=idx){folds.next();}
        if folds.peek().is_none_or(|(r,_)|!r.contains(&idx)){lines.push(i+2);}
    }
    Cow::Owned(numbers.split('\n').map(|n|{
        if n.is_empty(){return String::new();}
        offset+=1;lines.get(offset-1).map_or_else(||n.to_string(),usize::to_string)
    }).collect::<Vec<_>>().join("\n"))
}

pub(super) fn controls(s:&State,edit:&TextEdit,layout:&Prepared)->Option<El> {
    if edit.is_composing(){return None;}
    let cache=rune::runtime_slot(||None::<(String,Vec<Range<usize>>)>,None);
    let mut cache=cache.borrow_mut();
    if cache.as_ref().is_none_or(|(text,_)|*text!=edit.text) {
        *cache=Some((edit.text.clone(),regions(&edit.text)));
    }
    let mut ranges=cache.as_ref()?.1.clone();
    let folds=edit.replacements();
    ranges.retain(|r|!folds.iter().any(|(f,_)|f.contains(&r.start)));
    ranges.truncate(128);
    ranges.extend(folds.iter().map(|(r,_)|r.clone()));
    if ranges.is_empty(){return None;}
    ranges.sort_by_key(|r|r.start);
    let thread=s.draft_key()?;
    let t=s.preferences.theme();
    let mut gutter=col().w(18.0).min_w(18.0).h(layout.lines.last()?.y+layout.lines.last()?.height+40.0);
    for range in ranges {
        let folded=folds.iter().any(|(r,_)|r.start==range.start);
        let pos=edit.display_index(range.start);
        let line=layout.lines.partition_point(|l|l.start<=pos).saturating_sub(1);
        let number=edit.text[..range.start].matches('\n').count()+1;
        let title=format!("{} line {number}",if folded {"Unfold"}else{"Fold"});
        let key=thread.clone();
        let button=el().absolute(0.0,20.0+layout.lines[line].y).size(18.0,26.6).center().radius(4.0)
            .key(format!("editor-fold-{number}")).role("button").label(&title).help(&title).expanded(!folded)
            .controls(format!("composer-{thread}")).focusable(true).focus_ring(1.0,0.0,t.ink).hover_fill(t.hover)
            .child(crate::shell::icon(s,if folded {"ChevronRight"}else{"ChevronDown"},13.0,t.muted));
        gutter=gutter.child(crate::dialogs::press(button,move |s,tx|{
            if s.draft_key()!=Some(&key){return;}
            if let Some(d)=s.composer.drafts.get_mut(&key){toggle(&mut d.text,range.clone());}
            tx.focus(format!("composer-{key}"),true);
        }));
    }
    Some(gutter)
}

#[test]fn heading_folds_preserve_source_and_original_line_numbers(){
    let src="# Root\ntext\n## Child\n尾\n# Next\nbody";
    let mut edit=TextEdit::new(src);
    let range=regions(src)[0].clone();
    toggle(&mut edit,range.clone());
    assert_eq!(edit.display().0,"# Root …\n# Next\nbody");
    assert_eq!(numbers(&edit,"1\n\n2\n3"),"1\n\n5\n6");
    toggle(&mut edit,range);assert_eq!(edit.display().0,src);assert_eq!(edit.text,src);
}
