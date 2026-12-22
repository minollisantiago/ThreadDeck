//! Electron Catch Up presentation; published-history and read-receipt policy stays in the parent.
use super::*;
use rune::{Anim, Color, Icon, Span, LineLayout};

fn font(size:f32,weight:f32)->TextStyle{TextStyle::new(size,weight).lh(size*1.55).tracking(0.0)}
fn icon(name:&str,size:f32,color:Color)->El{
    macro_rules! glyph{($name:literal)=>{&Icon{name:concat!("review-",$name),view:24.0,body:include_str!(concat!("../assets/catchup/",$name,".svg"))}};}
    let icon=match name{"Newspaper"=>glyph!("Newspaper"),"ArrowRight"=>glyph!("ArrowRight"),"RefreshCw"=>glyph!("RefreshCw"),_=>glyph!("X")};
    rune::icon(icon,size).color(color).a11y_hidden()
}
fn tab(s:&State,key:&str,label:&str,callback:impl Fn(&mut State,&mut Tx)+'static)->El{
    let t=s.preferences.theme();
    crate::dialogs::press(row().key(key).role("button").label(label).focusable(true).padding(10.0).gap(8.0).center_y().min_w(0.0)
        .focus_ring(2.0,3.0,t.accent),callback)
}
pub fn tabs(s:&State,pane_width:f32)->El{
    let t=s.preferences.theme();let color=if s.catch_up.visible{t.ink}else{t.muted};
    let review=row().key("review-tab-group").center_y().border_sides([0.0,0.0,2.0,0.0],if s.catch_up.visible{t.accent}else{Color::TRANSPARENT})
        .child(tab(s,"review-tab","Review summary",open).checked(s.catch_up.visible)
            .child(icon("Newspaper",13.0,color)).child(text("Review summary").font(font(11.0,400.0)).color(color)))
        .child(tab(s,"review-close","Close review summary tab",|s,tx|{leave(s,tx);s.catch_up.tab_open=false;s.catch_up.entries.clear();})
            .size(32.0,32.0).center()
            .child(icon("X",12.0,color)));
    let mut out=row().key("catch-up-tabs").role("navigation").label("Workspace tabs").w_full().min_h(42.0).px(14.0).gap(6.0).center_y().border_sides([0.0,0.0,1.0,0.0],t.rule).child(review);
    if s.draft_key().is_some(){
        // Match the conversation header after inventory updates. The second
        // tab represents the selected thread or an unsent project draft.
        let title=crate::chat_header::selected_title(s).filter(|title|!title.is_empty()).unwrap_or("New thread");
        out=out.child(tab(s,"review-session-tab",title,leave).checked(!s.catch_up.visible).max_w(((pane_width-28.0)*0.55).max(0.0))
            .child(text(title).font(font(11.0,400.0)).color(t.muted).min_w(0.0).truncate().help_when_truncated(title)));
    }
    out
}
fn link(s:&State,key:String,label:String,size:f32,weight:f32,color:Color,session:Session)->El{
    let hovered=s.catch_up.hovered.as_deref()==Some(&key);let hover_key=key.clone();let t=s.preferences.theme();
    let mut value=text(&label).key(key).label(&label).font(font(size,weight)).color(color).focusable(true).focus_ring(2.0,3.0,t.accent)
        .on_hover_change(move|s:&mut State,inside,_|{if inside{s.catch_up.hovered=Some(hover_key.clone());}else if s.catch_up.hovered.as_ref()==Some(&hover_key){s.catch_up.hovered=None;}})
        .on_press(move|s:&mut State,tx:&mut Tx|crate::open_thread(s,session.clone(),tx)).role("link");
    if hovered{value=value.spans(vec![Span::new(0,label.len()).underline(color)]);}value
}
fn muted(s:&State,value:impl Into<String>)->El{text(value).font(TextStyle::new(11.0,400.0).lh(19.8)).color(s.preferences.theme().muted).w_full().wrap()}
fn excerpt_row(s:&State,author:&str,value:&str)->El{
    let t=s.preferences.theme();
    // Inline author labels indent only the first visual line, not every wrapped line.
    el().role("paragraph").label(format!("{author}: {value}")).w_full().my(8.0)
        .child(text(value).selectable(true).font(TextStyle::new(12.0,400.0).lh(22.2)).color(t.muted).w_full().wrap_anywhere()
            .line_layouts(vec![LineLayout{first_line_x:52.0,..Default::default()}]))
        .child(text(author).font(TextStyle::new(10.0,400.0).lh(22.2)).color(t.text).w(52.0).absolute(0.0,0.0).a11y_hidden())
}
pub(super) fn review_row(s:&State,i:usize,viewport:f32)->El{
    let t=s.preferences.theme();let entry=&s.catch_up.entries[i];let thread=entry.thread();let mut out=col().key(format!("review-row-{thread}")).w_full();
    if i==0||s.catch_up.entries[i-1].project_id!=entry.project_id{
        let count=s.catch_up.entries.iter().filter(|e|e.project_id==entry.project_id).count();
        out=out.child(row().role("heading").level(2).label(&entry.project).w_full().gap(10.0).center_y().pt(if i==0{0.0}else{28.0}).pb(14.0)
            .child(text("#").font(font(15.0,500.0)).color(t.subtle))
            .child(text(&entry.project).font(font(15.0,500.0)).color(t.text).min_w(0.0).wrap_anywhere())
            .child(text(format!("{count} {}",if count==1{"thread"}else{"threads"})).font(font(10.0,400.0)).color(t.muted).pl(4.0)));
    }
    let label=if entry.session.status=="working"||entry.session.agent_count>0{"Still working"}else{match entry.session.status.as_str(){"input"=>"Needs your input","permission"=>"Permission needed","error"=>"Needs attention",_=>"New response"}};
    let title=link(s,format!("review-title-{thread}"),entry.session.title.clone(),13.0,500.0,t.text,entry.session.clone()).w_full().wrap_anywhere();
    let title=el().role("heading").level(3).min_w(0.0).child(title);
    let heading=if viewport<=500.0{col().gap(8.0)}else{row().gap(16.0)};
    let mut card=col().key(format!("review-card-{thread}")).role("article").label(&entry.session.title).w_full().pt(19.0).pb(22.0).border_sides([1.0,0.0,0.0,0.0],t.rule)
        .child(heading.w_full().pb(12.0).child(if viewport<=500.0{title.w_full()}else{title.grow(1.0)})
            .child(text(label).font(font(9.0,400.0)).color(if attention(&entry.session.status){t.ink}else{t.muted}).px(7.0).py(3.0).radius(4.0)
                .fill(if attention(&entry.session.status){t.accent.alpha(0.1)}else{t.row})));
    card=match s.catch_up.cache.get(&entry.key()){
        None|Some(Preview::Loading)=>card.child(muted(s,"Loading the latest exchange…").role("status").my(11.0)),
        Some(Preview::Failed(error))=>{
            let entry=entry.clone();
            card.child(muted(s,"The latest exchange could not be loaded.").help(error.clone()).role("status").my(11.0))
                .child(row().key(format!("review-retry-{thread}")).role("button").label("Retry latest exchange").focusable(true).px(9.0).py(5.0).gap(8.0).center_y().hover_fill(t.row).hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,3.0,t.accent)
                    .child(icon("RefreshCw",12.0,t.muted)).child(text("Retry").font(font(10.0,400.0)).color(t.muted))
                    .on_press(move|s:&mut State,tx:&mut Tx|{request(s,entry.clone(),true);tx.request_poll();}))
        }
        Some(Preview::Ready(exchange))=>{
            for(author,value)in[("You",&exchange.user),("Agent",&exchange.agent)]{if let Some(value)=value{card=card.child(excerpt_row(s,author,value));}}
            if exchange.user.is_none()&&exchange.agent.is_none(){card=card.child(muted(s,"No text preview available. Open the thread to view its activity.").my(11.0));}
            if exchange.stale{card=card.child(muted(s,"Cached exchange · latest activity may be unavailable.").my(11.0));}card
        }
    };
    let key=format!("review-open-{thread}");let hover_key=key.clone();let session=entry.session.clone();
    let mut label=text("Open thread").font(font(11.0,400.0)).color(t.ink);
    if s.catch_up.hovered.as_ref()==Some(&key){label=label.spans(vec![Span::new(0,11).underline(t.ink)]);}
    card=card.child(row().key(key).label("Open thread").focusable(true).mt(10.0).gap(8.0).center_y().focus_ring(2.0,3.0,t.accent)
        .on_hover_change(move|s:&mut State,inside,_|{if inside{s.catch_up.hovered=Some(hover_key.clone());}else if s.catch_up.hovered.as_ref()==Some(&hover_key){s.catch_up.hovered=None;}})
        .child(label).child(icon("ArrowRight",13.0,t.ink)).on_press(move|s:&mut State,tx:&mut Tx|crate::open_thread(s,session.clone(),tx)).role("link"));
    let entry=entry.clone();
    out.child(card.on_visible(move|s:&mut State,visible,tx|{if visible&&s.catch_up.visible{request(s,entry.clone(),false);tx.request_poll();}}))
}
pub fn view(s:&State,viewport:f32)->El{
    let t=s.preferences.theme();let mut content=col().key("review-summary-content").w_full().max_w(960.0)
        .child(text("Pending review").role("heading").level(1).font(TextStyle::new(16.0,500.0).lh(24.0).tracking(0.0)).color(t.text).pb(24.0));
    if !s.chat_header.connected(){content=content.child(muted(s,"Connection unavailable or stale. This overview may not include the latest activity.").role("status").my(11.0));}
    if let Some(error)=&s.catch_up.error{content=content.child(muted(s,error.clone()).role("status").my(11.0));}
    content=if s.catch_up.entries.is_empty(){content.child(muted(s,"No unread threads to review.").my(11.0))}
        else{content.child(col().key("review-summary-rows").w_full().growth(rune::GrowthSpec::default())
            .virtual_rows(s.catch_up.entries.len(),270.0,|s:&State,i|s.catch_up.entries[i].thread().into(),move|s,i|review_row(s,i,viewport)))};
    col().key("review-summary").role("region").label("Review summary").w_full().grow(1.0).min_h(0.0).items_center()
        .px(if viewport<=900.0{22.0}else{46.0}).pt(if viewport<=900.0{24.0}else{28.0}).pb(40.0).fill(t.ground).scroll(ScrollSpec::default()).child(content)
}

#[cfg(test)]mod tests{
    use super::*;
    const THREAD:&str="1580548865910898688";
    fn state()->State{
        let mut s=crate::initial();s.demo=true;s.replay_mode=false;s.catch_up=CatchUp::new(true);s.seen.clear();
        let session:Session=serde_json::from_value(serde_json::json!({"id":"session-fixture","title":"Review the source-matched summary","threadId":THREAD,"status":"permission","updatedAt":20,"responseAt":20,"agentCount":0})).unwrap();
        s.catch_up.entries=vec![Entry{project:"Fixture project".into(),project_id:"fixture".into(),session}];
        s.catch_up.visible=true;s.catch_up.tab_open=true;
        let key=s.catch_up.entries[0].key();
        s.catch_up.cache.insert(key,Preview::Ready(Exchange{user:Some("Keep my draft safe while reviewing.".into()),agent:Some("The completed exchange is available for your review.".into()),stale:true}));s
    }
    fn runtime(viewport:f32)->rune::Runtime<State>{
        let mut rt=rune::Runtime::new(state(),|s:&State,cx|col().w_full().h_full().child(tabs(s,cx.window_size().0)).child(view(s,cx.window_size().0)),(viewport,900.0),rune::Env::new(true,1.0));rt.frame(0.0);rt
    }
    #[test]fn review_content_uses_source_measure_and_grouped_close_tab(){
        let rt=runtime(1600.0);
        assert!((rt.presented("review-summary-content").unwrap().0[2]-960.0).abs()<0.1);
        let group=rt.presented("review-tab-group").unwrap().0;let close=rt.presented("review-close").unwrap().0;
        assert!(close[0]>=group[0]&&close[0]+close[2]<=group[0]+group[2]+0.1);
        assert!(rt.find(&format!("review-title-{THREAD}")).is_some());
        assert!(rt.state.seen.is_empty());assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn titles_open_threads_without_marking_the_summary_as_read(){
        let mut rt=runtime(800.0);let(x,y)=rt.find(&format!("review-title-{THREAD}")).unwrap();rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        assert_eq!(rt.state.thread.as_deref(),Some(THREAD));assert!(!rt.state.catch_up.visible);
        assert!(rt.state.seen.is_empty());assert!(rt.state.composer.outgoing.is_empty());
    }
    #[test]fn narrow_summary_uses_source_gutters_and_retry_only_queues_history(){
        let mut rt=runtime(480.0);let bounds=rt.presented("review-summary-content").unwrap().0;
        assert!((bounds[0]-22.0).abs()<0.1);assert!((bounds[2]-436.0).abs()<0.1);
        let key=rt.state.catch_up.entries[0].key();rt.state.catch_up.cache.insert(key,Preview::Failed("Synthetic unavailable history".into()));rt.frame(0.0);
        let(x,y)=rt.find(&format!("review-retry-{THREAD}")).unwrap();rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        assert_eq!(rt.state.catch_up.queue.len(),1);assert!(rt.state.composer.outgoing.is_empty());assert!(rt.state.seen.is_empty());
    }
}
