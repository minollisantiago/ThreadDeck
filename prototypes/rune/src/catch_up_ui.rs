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
    crate::dialogs::press(row().key(key).role("button").label(label).focusable(true).center_y().min_w(0.0)
        .hover_fill(t.row).focus_ring(2.0,2.0,t.accent),callback)
}
pub fn tabs(s: &State) -> El {
    let t = s.preferences.theme();
    let small = crate::responsive::small(s);
    let summary = s.catch_up.visible;
    let line = |active| if active { t.accent } else { Color::TRANSPARENT };
    let label = |title: &str, active| text(title).font(font(if small {13.0} else {15.0}, 600.0))
        .color(if active {t.text} else {t.muted});
    let mut out = row().key("catch-up-tabs").role("navigation").label("Workspace tabs")
        .w_full().gap(if small {14.0} else {20.0}).center_y();
    if s.draft_key().is_some() {
        let title = crate::chat_header::selected_title(s).filter(|title| !title.is_empty()).unwrap_or("New conversation");
        out = out.child(tab(s, "review-session-tab", title, leave).checked(!summary).shrink().h(42.0)
            .border_sides([0.0,0.0,2.0,0.0], line(!summary))
            .child(label(title, !summary).key("chat-title").min_w(0.0).shrink().truncate().help_when_truncated(title)));
    }
    out.child(row().key("review-tab-group").center_y().h(42.0)
        .border_sides([0.0,0.0,2.0,0.0], line(summary))
        .child(tab(s, "review-tab", "Review summary", open).checked(summary).h(40.0)
            .child(label("Review summary", summary)))
        .child(tab(s, "review-close", "Close review summary tab", |s,tx| {
            leave(s,tx); s.catch_up.tab_open=false; s.catch_up.entries.clear();
        }).help("Close review summary tab").size(32.0,32.0).center().radius(6.0)
            .child(icon("X",14.0,t.subtle))))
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
fn placeholder(s:&State,thread:&str,index:usize)->El {
    use crate::ui::loading::{fraction,shape};
    let reduced=s.transcript_reduced_motion.get();
    let line=|width,indent|row().w_full().h(22.2).center_y()
        .child(fraction(shape(s,reduced,4.0).h(8.0).ml(indent),width));
    col().key(format!("review-loading-{thread}")).role("status").label("Loading the latest exchange")
        .w_full().my(8.0)
        .child(text("Agent").font(TextStyle::new(10.0,400.0).lh(22.2)).color(s.preferences.theme().text).w(52.0).absolute(0.0,0.0).a11y_hidden())
        .child(line(92.0,52.0)).child(line(94.0,0.0)).child(line(if index%2==0{53.0}else{31.0},0.0))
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
    let result=col().key(format!("review-result-{thread}")).w_full();
    let preview=match s.catch_up.cache.get(&entry.key()){
        None|Some(Preview::Loading)=>placeholder(s,thread,i),
        Some(Preview::Failed(error))=>{
            let entry=entry.clone();
            result.child(muted(s,"The latest exchange could not be loaded.").help(error.clone()).role("status").my(11.0))
                .child(row().key(format!("review-retry-{thread}")).role("button").label("Retry latest exchange").focusable(true).px(9.0).py(5.0).gap(8.0).center_y().hover_fill(t.row).hover_motion(Anim::INSTANT,Anim::INSTANT).focus_ring(2.0,3.0,t.accent)
                    .child(icon("RefreshCw",12.0,t.muted)).child(text("Retry").font(font(10.0,400.0)).color(t.muted))
                    .on_press(move|s:&mut State,tx:&mut Tx|{request(s,entry.clone(),true);tx.request_poll();}))
        }
        Some(Preview::Ready(exchange))=>{
            let mut result=result;
            for(author,value)in[("You",&exchange.user),("Agent",&exchange.agent)]{if let Some(value)=value{result=result.child(excerpt_row(s,author,value));}}
            if exchange.user.is_none()&&exchange.agent.is_none(){result=result.child(muted(s,"No text preview available. Open the thread to view its activity.").my(11.0));}
            if exchange.stale{result=result.child(muted(s,"Cached exchange · latest activity may be unavailable.").my(11.0));}result
        }
    };
    let ease=rune::Easing::cubic(0.42,0.0,0.58,1.0);
    let reduced=s.transcript_reduced_motion.get();
    let mut preview=if reduced {preview} else {preview.transition(rune::Transition::opacity())
        .transition_motion(rune::Curve::tween(0.29,ease),rune::Curve::tween(0.18,ease))};
    // The virtual list snaps child Y positions. Ease a single clipped slot
    // instead, measuring the full wrapped exchange independently of its height.
    let version=entry.key();
    let mut slot=col().key(format!("review-slot-{thread}")).w_full();
    if let Some(reveal)=s.catch_up.reveals.get(&version) {
        let reserved=3.0*22.2+16.0;
        let height=reserved+(reveal.measured.unwrap_or(reserved)-reserved)*reveal.progress;
        slot=slot.h(height).clip_rounded(0.0);
        preview=preview.absolute(0.0,0.0).on_layout(move|s:&mut State,[_,_,_,h]|{
            if let Some(reveal)=s.catch_up.reveals.get_mut(&version){reveal.measured=Some(h);}
        });
    }
    card=card.child(slot.child(preview));
    let key=format!("review-open-{thread}");let hover_key=key.clone();let session=entry.session.clone();
    let mut label=text("Open thread").font(font(11.0,400.0)).color(t.ink);
    if s.catch_up.hovered.as_ref()==Some(&key){label=label.spans(vec![Span::new(0,11).underline(t.ink)]);}
    let link=row().key(key).label("Open thread").focusable(true).mt(10.0).gap(8.0).center_y().focus_ring(2.0,3.0,t.accent)
        .on_hover_change(move|s:&mut State,inside,_|{if inside{s.catch_up.hovered=Some(hover_key.clone());}else if s.catch_up.hovered.as_ref()==Some(&hover_key){s.catch_up.hovered=None;}})
        .child(label).child(icon("ArrowRight",13.0,t.ink)).on_press(move|s:&mut State,tx:&mut Tx|crate::open_thread(s,session.clone(),tx)).role("link");
    card=card.child(link);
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
        .px(if viewport<=900.0{22.0}else{46.0}).pt(if viewport<=900.0{24.0}else{28.0}).pb(40.0).scroll(ScrollSpec::default()).child(content)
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
        let mut rt=rune::Runtime::new(state(),|s:&State,cx|col().w_full().h_full().child(crate::chat_header::view(s)).child(view(s,cx.window_size().0)),(viewport,900.0),rune::Env::new(true,1.0));rt.frame(0.0);rt
    }
    #[test]
    fn preview_reserves_three_lines_and_eases_to_the_measured_excerpt(){
        for (width,words) in [(1600.0,1),(480.0,44)] {
            let mut s=state();s.window_visible=true;
            let key=s.catch_up.entries[0].key();s.catch_up.cache.insert(key.clone(),Preview::Loading);
            let mut rt=rune::Runtime::new(s,|s:&State,cx|view(s,cx.window_size().0),(width,900.0),rune::Env::new(true,1.0));
            for _ in 0..8{rt.frame(0.016);}
            let height=rt.presented(&format!("review-loading-{THREAD}")).unwrap().0[3];
            assert!((height-66.6).abs()<0.1,"{height}");
            let link=format!("review-open-{THREAD}");
            let start=rt.presented(&link).unwrap().0[1];
            rt.update(|s,tx|complete_preview(s,key,Ok(Exchange{agent:Some("response ".repeat(words)),user:None,stale:false}),0.0,tx));
            for tick in 0..8{rt.update(|s,tx|{advance_reveals(s,tick as f64*0.016,tx);});rt.frame(0.016);}
            let mid=rt.presented(&link).unwrap().0[1];
            let alpha=rt.presented(&format!("review-result-{THREAD}")).unwrap().1;
            for tick in 8..48{rt.update(|s,tx|{advance_reveals(s,tick as f64*0.016,tx);});rt.frame(0.016);}
            let end=rt.presented(&link).unwrap().0[1];
            assert!(mid>start.min(end) && mid<start.max(end),"{start} -> {mid} -> {end} alpha {alpha}");
            assert!(alpha>0.0 && alpha<1.0,"{alpha}");
            assert!(rt.state.seen.is_empty());
        }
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
    #[test]
    fn long_title_leaves_room_for_review_and_close_in_both_views() {
        for width in [320.0, 960.0] {
            let mut s = state();
            s.thread = Some(THREAD.into());
            let mut session = s.catch_up.entries[0].session.clone();
            session.title = "Long thread title ".repeat(16);
            crate::chat_header::select(&mut s, &session);
            s.responsive.width = width;
            let mut rt = rune::Runtime::new(s, |s:&State, _| col().w_full().h_full().child(crate::chat_header::view(s)), (width,600.0), rune::Env::new(true,1.0));
            for visible in [true, false] {
                rt.state.catch_up.visible = visible;
                rt.frame(0.0);
                let thread = rt.presented("review-session-tab").unwrap().0;
                let review = rt.presented("review-tab").unwrap().0;
                let close = rt.presented("review-close").unwrap().0;
                assert!(thread[2] > 0.0 && thread[0]+thread[2] < review[0]);
                assert!(close[0]+close[2] <= width && close[2] >= 28.0, "{width}: {thread:?} {review:?} {close:?}");
            }
        }
    }
    #[test]fn narrow_summary_uses_source_gutters_and_retry_only_queues_history(){
        let mut rt=runtime(480.0);let bounds=rt.presented("review-summary-content").unwrap().0;
        assert!((bounds[0]-22.0).abs()<0.1);assert!((bounds[2]-436.0).abs()<0.1);
        let key=rt.state.catch_up.entries[0].key();rt.state.catch_up.cache.insert(key,Preview::Failed("Synthetic unavailable history".into()));rt.frame(0.0);
        let(x,y)=rt.find(&format!("review-retry-{THREAD}")).unwrap();rt.pointer_down(x,y);rt.pointer_up(x,y);rt.frame(0.0);
        assert_eq!(rt.state.catch_up.queue.len(),1);assert!(rt.state.composer.outgoing.is_empty());assert!(rt.state.seen.is_empty());
    }
}
