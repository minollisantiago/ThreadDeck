//! Calendar-specific native presentation. Evidence comes from the retained report,
//! never current Git inference, invented hours or background network reads.
use super::*;
use rune::{el,text};
const HOUR: f32=52.0;
fn title(s:&State,value:impl Into<String>)->El {copy(s,value).font(TextStyle::new(14.0,500.0))}
fn day(value:i64,zone:&str)->String {chrono::DateTime::from_timestamp_millis(value).unwrap().with_timezone(&zone.parse::<chrono_tz::Tz>().unwrap()).format("%a %b %d").to_string()}
fn hours(value:f64)->String {let m=(value*60.0).round() as u64;format!("{}h {}m",m/60,m%60)}
fn amount(value:Option<f64>)->String {value.map(|v|v.to_string()).unwrap_or_else(||"Unavailable".into())}
fn project_color(s:&State,value:&str)->rune::Color {if value.len()==7 && value.starts_with('#') && value[1..].bytes().all(|b|b.is_ascii_hexdigit()) {crate::appearance::hex(value)}else{s.preferences.theme().accent}}
pub(super) fn timeline(s:&State,r:&Report)->El {
    let w=&s.plugins.calendar_view;let d=&r.data;let t=s.preferences.theme();let day_width=((w.timeline_width-56.0)/d.dates.len() as f32).max(96.0);let width=56.0+day_width*d.dates.len() as f32;
    let today=Utc::now().with_timezone(&d.timezone.parse::<chrono_tz::Tz>().unwrap()).date_naive();
    let mut heading=row().w(width).h(52.0).child(el().w(56.0).h_full());
    let mut times=el().w(56.0).h(24.0*HOUR);
    for hour in 0..24 {times=times.child(text(format!("{hour:02}:00")).font(TextStyle::new(10.0,400.0)).color(t.subtle).absolute(0.0,hour as f32*HOUR).w(50.0));}
    let mut columns=row().w(width).h(24.0*HOUR).child(times);let mut shown=0;
    for (index,date) in d.dates.iter().enumerate() {
        let local=chrono::DateTime::from_timestamp_millis(*date).unwrap().with_timezone(&d.timezone.parse::<chrono_tz::Tz>().unwrap()).date_naive();
        heading=heading.child(col().w(day_width).h_full().padding(6.0).gap(4.0).border(1.0,t.rule).child(title(s,day(*date,&d.timezone))).child(copy(s,if local==today {"Today".into()} else if local>today {"Upcoming".into()} else {hours(d.daily[index])}).color(if local==today {t.ink}else{t.subtle})));
        let mut column=el().key(format!("calendar-day-{index}")).label(format!("{} · {}",day(*date,&d.timezone),d.timezone)).w(day_width).h(24.0*HOUR).border_sides([0.0,1.0,0.0,0.0],t.rule);
        for hour in 0..24 {column=column.child(el().absolute(0.0,hour as f32*HOUR).w_full().h(1.0).fill(t.rule).a11y_hidden());}
        for (i,b) in d.blocks.iter().enumerate().filter(|(_,b)|b.day==index) {
            let session=d.sessions.iter().find(|session|session.id==b.session).unwrap();
            if w.filter.as_deref().is_some_and(|f|session.project_directory.as_deref().unwrap_or(&session.directory)!=f){continue;}shown+=1;
            let x=(b.lane/b.lanes) as f32*day_width+2.0;let y=b.minute as f32/60.0*HOUR;
            // A visible minimum is a hit target, never additional reported time.
            let height=((b.duration.max(28.0)/60.0) as f32*HOUR).min((24.0*HOUR-y).max(28.0/60.0*HOUR));
            let label=format!("{} · {} · {} to {} · {} minutes{}{}",session.title,session.project,clock(b.start,&d.timezone),clock(b.end,&d.timezone),b.duration,if b.duration==0.0{" (duration unknown)"}else{""},if session.commits.is_empty(){" · No linked commits (not failure)"}else{""});
            let color=project_color(s,&session._color);
            column=column.child(el().key(format!("calendar-block-{i}")).role("button").label(&label).help(&label).focusable(true).absolute(x,y).size((day_width/b.lanes as f32-4.0).max(1.0),height).padding(4.0).radius(5.0).fill(color.alpha(0.10)).border(1.0,color.alpha(0.65)).hover_fill(t.row).focus_ring(2.0,1.0,t.ink).clip_rounded(5.0)
                .child(text(&session.title).font(TextStyle::new(11.0,500.0)).color(t.text).w_full().wrap())
                .on_press(move|s:&mut State,tx:&mut Tx|{s.plugins.calendar_view.selected=Some(i);s.plugins.calendar_view.detail_return=format!("calendar-block-{i}");tx.focus("calendar-detail-close",true);}));
        }
        columns=columns.child(column);
    }
    let offsets=w.scrolls.get(&serde_json::to_string(&r.request).unwrap()).cloned();
    let vertical=offsets.clone();
    let mut out=col().key("calendar-timeline-host").w_full().gap(6.0).child(copy(s,"Recorded activity calendar · scroll vertically for hours, Shift+wheel horizontally for days. Blocks with no linked commits are evidence, not failures."))
        .child(col().key("calendar-days").role("region").label("Scrollable reporting days").focusable(true).focus_ring(2.0,1.0,t.ink).w_full().scroll_x().on_layout(|s:&mut State,[_,_,width,_]|s.plugins.calendar_view.timeline_width=width).on_scroll_offset(move|pos|{if let Some(offsets)=&offsets {offsets.set([pos.offset[0],offsets.get()[1]]);}})
            .child(col().w(width).child(heading).child(col().key("calendar-timeline").role("region").label("Scrollable recorded activity hours").focusable(true).focus_ring(2.0,1.0,t.ink).w_full().h(420.0).scroll(ScrollSpec::default()).on_scroll_offset(move|pos|{if let Some(offsets)=&vertical {offsets.set([offsets.get()[0],pos.offset[1]]);}}).child(columns))));
    if shown==0 {out=out.child(copy(s,"No recorded activity in this selection. Check coverage before interpreting this as an empty period.").key("calendar-empty"));}out
}
pub(super) fn summary(s:&State,r:&Report)->El {
    let d=&r.data;let w=&s.plugins.calendar_view;let t=s.preferences.theme();
    let chosen=w.filter.as_ref().and_then(|dir|d.projects.iter().find(|p|&p.directory==dir));
    let mut out=col().key("calendar-summary").w_full().gap(12.0)
        .child(title(s,"Estimated session activity")).child(copy(s,hours(chosen.map_or(d.hours,|p|p.hours))).font(TextStyle::new(24.0,500.0)))
        .child(copy(s,"Parallel intervals counted once. Agent-session estimates, not human working hours."))
        .child(title(s,"Projects · display filter only"))
        .child(button(s,"calendar-summary-all","All report projects",|s,_|s.plugins.calendar_view.filter=None).checked(w.filter.is_none()));
    for (i,p) in d.projects.iter().enumerate() {let directory=p.directory.clone();out=out.child(button(s,&format!("calendar-summary-project-{i}"),&format!("{} · {} · {} sessions",p.name,hours(p.hours),p.sessions),move|s,_|s.plugins.calendar_view.filter=Some(directory.clone())).checked(chosen.is_some_and(|v|v.directory==p.directory)).border_sides([0.0,0.0,0.0,3.0],project_color(s,&p._color)));}
    out=out.child(title(s,"Activity by day · full report"));let max=d.daily.iter().copied().fold(1.0,f64::max);
    for (i,value) in d.daily.iter().enumerate() {out=out.child(col().w_full().gap(3.0).child(copy(s,format!("{} · {}",day(d.dates[i],&d.timezone),hours(*value)))).child(el().w_frac((*value/max) as f32).h(5.0).fill(t.accent).radius(2.0).a11y_hidden()));}
    out=out.child(title(s,"Repository commits by day")).child(copy(s,"Retained Git commits, including those without session links. — means evidence unavailable, not zero."));
    let mut table=col().key("calendar-repository-table").role("table").label("Repository commits by reporting day").w_full().gap(4.0);
    let mut header=row().role("row").w_full().gap(4.0).child(copy(s,"Repository").role("columnheader").w(84.0));
    for date in &d.dates {header=header.child(copy(s,day(*date,&d.timezone)).role("columnheader").grow(1.0).min_w(0.0));}table=table.child(header);
    for (i,p) in d.projects.iter().enumerate() {
        let repo=d.repository_activity.as_ref().and_then(|rows|rows.iter().find(|v|v.directory==p.directory));
        let mut cells=row().role("row").w_full().gap(4.0).child(copy(s,&p.name).role("rowheader").w(84.0));
        for (j,date) in d.dates.iter().enumerate() {
            let entry=repo.and_then(|repo|repo.days.get(j));let available=entry.filter(|v|v.available);
            let label=match available {Some(v)=>format!("{} · {} · {} commits · files {} · added {} · deleted {} · binary {} · missing stats {}. Repository totals, not confirmed session linkage.",p.name,day(*date,&d.timezone),v.commits,amount(v.files),amount(v.added),amount(v.deleted),amount(v.binary),amount(v.missing_stats)),None=>format!("{} · {} · Git evidence unavailable (not zero)",p.name,day(*date,&d.timezone))};
            cells=cells.child(el().key(format!("calendar-repository-{i}-{j}")).role("cell").label(&label).help(label).focusable(true).focus_ring(2.0,1.0,t.ink).grow(1.0).min_w(0.0).h(32.0).center().radius(4.0).fill(if available.is_some_and(|v|v.commits>0.0){t.accent.alpha(0.25)}else{t.row}).child(copy(s,available.map(|v|v.commits.to_string()).unwrap_or_else(||"—".into()))));
        }
        table=table.child(cells);
    }
    out=out.child(table).child(title(s,"Recorded token usage"));
    let selected_usage=chosen.and_then(|p|p.usage.as_ref()).or_else(||if chosen.is_none(){d.usage.as_ref()}else{None});
    out=out.child(copy(s,usage(selected_usage))).child(copy(s,"Recorded subagent model calls are included once in parent token totals without adding activity hours. Calls outside parent blocks remain in session/summary totals."));
    for p in &d.projects {out=out.child(copy(s,format!("{} · {}",p.name,usage(p.usage.as_ref()))));}
    out=out.child(title(s,"Tokens by day · full report"));
    for (i,date) in d.dates.iter().enumerate(){out=out.child(copy(s,format!("{} · {}",day(*date,&d.timezone),usage(d.daily_usage.as_ref().and_then(|rows|rows.get(i))))));}
    out=out.child(title(s,"Branches worked on"));
    if let Some(branches)=d.branches.as_ref().filter(|v|!v.is_empty()){for b in branches {out=out.child(copy(s,format!("{} · {} · {} confirmed historical commits",b.project,b.name,b.commits)));}}else{out=out.child(copy(s,"Historical branch evidence unavailable."));}
    out=out.child(copy(s,format!("Branch counts use recorded Git branch/hash evidence, not current containment. {} linked commits lack confirmed historical branch evidence.",d.unattributed_branch_commits.map(|v|v.to_string()).unwrap_or_else(||"Unknown number of".into()))));
    let no_linked:Vec<_>=d.sessions.iter().filter(|session|session.commits.is_empty()).collect();
    out=out.child(title(s,format!("No linked commits · {} sessions",no_linked.len()))).child(copy(s,"Research and planning can succeed without commits. Active status, unavailable Git and no recorded final response are not failure."));
    for (i,session) in no_linked.iter().enumerate(){let index=d.blocks.iter().position(|b|b.session==session.id);if let Some(index)=index{out=out.child(button(s,&format!("calendar-summary-session-{i}"),&format!("{} · {}",session.title,session.status),move|s,tx|{s.plugins.calendar_view.selected=Some(index);s.plugins.calendar_view.detail_return=format!("calendar-summary-session-{i}");tx.focus("calendar-detail-close",true);}));}}
    out=out.child(title(s,"Activity report")).child(copy(s,d.summary.lines.join("\n"))).child(title(s,"Evidence-based follow-ups"));
    for (i,f) in d.summary.followups.iter().enumerate(){if let Some(index)=d.blocks.iter().position(|b|b.session==f.id){out=out.child(button(s,&format!("calendar-summary-followup-{i}"),&f.text,move|s,tx|{s.plugins.calendar_view.selected=Some(index);s.plugins.calendar_view.detail_return=format!("calendar-summary-followup-{i}");tx.focus("calendar-detail-close",true);}));}else{out=out.child(copy(s,&f.text));}}
    out=out.child(title(s,"Coverage and timing")).child(copy(s,&d.method)).child(copy(s,d.notes.join("\n")));
    if let Some(inventory)=&d.inventory {for p in inventory{out=out.child(copy(s,format!("{} · {} retained sessions examined · {} represented subagents excluded",p.project,p.sessions,p.excluded_subagents.map(|v|v.to_string()).unwrap_or_else(||"Unknown number of".into()))));}}
    out.child(copy(s,format!("{} Git commits without a confirmed session link. Outcomes describe evidence at the reporting cutoff, not a current completion audit.",d.possible_commits.map(|v|v.to_string()).unwrap_or_else(||"Unknown number of".into()))))
}
