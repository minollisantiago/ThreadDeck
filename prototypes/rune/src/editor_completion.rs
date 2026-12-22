//! Markdown HTML completion only inserts tag-name text into the current draft.
use super::*;
use pulldown_cmark::{Event,Parser,Tag};

const TAGS:&str="a abbr address area article aside audio b base bdi bdo blockquote body br button canvas caption cite code col colgroup data datalist dd del details dfn dialog div dl dt em embed fieldset figcaption figure footer form h1 h2 h3 h4 h5 h6 head header hgroup hr html i iframe img input ins kbd label legend li link main map mark menu meta meter nav noscript object ol optgroup option output p picture pre progress q rp rt ruby s samp script search section select slot small source span strong style sub summary sup table tbody td template textarea tfoot th thead time title tr track u ul var video wbr";

pub(super) struct List { id:String, tags:Vec<&'static str>, index:usize }

fn prefix(edit:&rune::TextEdit)->Option<&str>{
    if edit.is_composing() || edit.anchor!=edit.focus || edit.has_display_transforms() || edit.carets().len()!=1 || edit.text.len()>128*1024 {return None;}
    let head=edit.text.get(..edit.focus)?;
    let start=head.floor_char_boundary(head.len().saturating_sub(25));
    let at=start+head[start..].rfind('<')?;
    let value=&head[at+1..];
    if !value.bytes().all(|b|b.is_ascii_alphanumeric()) || head[..at].ends_with('\\') {return None;}
    for (event,r) in Parser::new(&edit.text).into_offset_iter().take(32768){
        if r.start>at {break;}
        if r.contains(&at) && matches!(event,Event::Code(_)|Event::Start(Tag::CodeBlock(_)|Tag::Link{..}|Tag::Image{..})){return None;}
    }
    Some(value)
}

pub(super) fn suggest(s:&State)->Option<List>{
    if !s.composer.expanded || s.commands.open || s.composer.dragging {return None;}
    let thread=s.draft_key()?;
    if s.preferences.vim_enabled() && !s.composer.vim_editor.as_ref().is_some_and(|(k,e)|k==thread && e.label()=="INSERT" && e.command.is_none()){return None;}
    let edit=&s.composer.drafts.get(thread)?.text;
    if !edit.focused {return None;}
    let value=prefix(edit)?.to_ascii_lowercase();
    let id=format!("{thread}:{}:{value}",edit.focus);
    let tags:Vec<_>=TAGS.split_whitespace().filter(|tag|tag.starts_with(&value) && *tag!=value).collect();
    let index=s.composer.editor_layout.completion.as_ref().filter(|(key,_)|*key==id).map_or(0,|(_,i)|*i);
    (index<tags.len()).then_some(List{id,tags,index})
}

impl List {
    pub(super) fn active(&self)->String {format!("editor-tag-{}",self.tags[self.index])}
    pub(super) fn view(self,s:&State)->El {
        let t=s.preferences.theme();
        let mut list=col().key("editor-tags").role("listbox").label("HTML tags")
            .anchored_fit("composer-tools",rune::Side::Top,rune::Align::Start,6.0).anchored_margin(12.0)
            .w(194.0).padding(4.0).radius(8.0).fill(t.surface).border(1.0,t.rule).shadow(6.0,18.0,rune::Color::BLACK.alpha(0.18));
        for (i,&tag) in self.tags.iter().enumerate().skip(self.index.saturating_sub(4)).take(5){
            let active=i==self.index;
            let id=self.id.clone();
            list=list.child(row().key(format!("editor-tag-{tag}")).role("option").label(tag).a11y_selected(active)
                .h(26.0).w_full().px(8.0).center_y().radius(4.0).hover_fill(t.hover).fill(if active{t.row}else{t.surface})
                .child(text(format!("<{tag}")).font(font(12.0)).color(if active{t.ink}else{t.text}))
                .on_press(move|s:&mut State,tx:&mut Tx|accept(s,tx,&id,tag)));
        }
        list
    }
}

fn accept(s:&mut State,tx:&mut Tx,id:&str,tag:&str){
    let Some(key)=s.draft_key().cloned() else{return;};
    let Some(d)=s.composer.drafts.get_mut(&key) else{return;};
    let Some(value)=prefix(&d.text) else{return;};
    if format!("{key}:{}:{}",d.text.focus,value.to_ascii_lowercase())!=id{return;}
    let n=value.len();
    d.text.insert(&tag[n..]);
    s.composer.editor_layout.completion=Some((format!("{key}:{}:{tag}",d.text.focus),usize::MAX));
    tx.focus(format!("composer-{key}"),true);
}

pub(super) fn key(s:&mut State,event:&rune::KeyEvent,tx:&mut Tx)->bool {
    use rune::Key;
    if event.mods!=Default::default() || !matches!(event.key,Key::Enter|Key::Up|Key::Down|Key::Escape) {
        s.composer.editor_layout.completion=None;return false;
    }
    let Some(list)=suggest(s) else{return false;};
    let count=list.tags.len();
    let index=match event.key {
        Key::Escape=>usize::MAX,
        Key::Down=>(list.index+1)%count,
        Key::Up=>(list.index+count-1)%count,
        Key::Enter=>{if !tx.key_repeat(){accept(s,tx,&list.id,list.tags[list.index]);}return true;},
        _=>return false,
    };
    s.composer.editor_layout.completion=Some((list.id,index));true
}
