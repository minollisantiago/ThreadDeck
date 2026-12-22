//! Calendar settings month grid. Only Show range commits the edited fields.
use super::*;
use rune::{Key, el, text};
use presentation::font;

#[derive(Clone, Copy)]
pub(super) struct Picker { from: bool, cursor: NaiveDate }

fn trigger(from: bool) -> &'static str { if from { "calendar-pick-from" } else { "calendar-pick-to" } }
fn today(w: &Workspace) -> NaiveDate {
    let zone = w.zone.text.parse::<chrono_tz::Tz>().unwrap_or(chrono_tz::UTC);
    Utc::now().with_timezone(&zone).date_naive()
}
fn focus(tx: &mut Tx, day: NaiveDate) {
    let key = format!("calendar-date-{day}");
    tx.focus(key.clone(), true);
    tx.scroll_into_view(key);
}
pub(super) fn field(s: &State, input: El, from: bool) -> El {
    let t = s.preferences.theme();
    let title = if from { "Choose start date" } else { "Choose end date" };
    let open = move |s: &mut State, tx: &mut Tx| {
        let w = &mut s.plugins.calendar_view;
        let cursor = date(if from { &w.from.text } else { &w.to.text }).unwrap_or_else(|_| today(w));
        w.picking = Some(Picker { from, cursor });
        focus(tx,cursor);
    };
    row().w_full().gap(4.0).center_y().child(input.w(0.0).grow(1.0).min_w(0.0))
        .child(crate::dialogs::press(el().key(trigger(from)).role("button").label(title).help(title)
            .size(32.0,32.0).center().focusable(true).focus_ring(2.0,1.0,t.ink).radius(6.0).hover_fill(t.row)
            .child(crate::shell::icon(s,"CalendarRange",15.0,t.muted)),open))
}
fn close(s:&mut State, tx:&mut Tx) {
    if let Some(p)=s.plugins.calendar_view.picking.take() {tx.focus(trigger(p.from),true);}
}
fn choose(s:&mut State, tx:&mut Tx, day:NaiveDate) {
    let w=&mut s.plugins.calendar_view;
    let Some(p)=w.picking else {return;};
    let field=if p.from {&mut w.from} else {&mut w.to};
    *field=TextEdit::new(day.to_string());
    w.validation=None;
    close(s,tx);
}
fn go(s:&mut State, tx:&mut Tx, day:NaiveDate) {
    if let Some(p)=&mut s.plugins.calendar_view.picking && (1..=9999).contains(&day.year()) {
        p.cursor=day; focus(tx,day);
    }
}
pub(super) fn view(s:&State,p:Picker)->El {
    let t=s.preferences.theme(); let w=&s.plugins.calendar_view;
    let current=today(w);
    let selected=date(if p.from {&w.from.text} else {&w.to.text}).ok();
    let first=p.cursor.with_day(1).unwrap();
    let start=first-Duration::days(first.weekday().num_days_from_sunday() as i64);
    let mut grid=col().key("calendar-month").w_full().max_w(362.0).max_h((s.responsive.height-116.0).max(180.0))
        .scroll(ScrollSpec::default()).padding(14.0).gap(5.0).fill(t.surface).border(1.0,t.rule).radius(12.0)
        .child(text(if p.from {"Start date"}else{"End date"}).font(font(11.0)).color(t.muted));
    let mut header=row().w_full().center_y();
    for next in [false,true] {
        let target=if next {p.cursor.checked_add_months(chrono::Months::new(1))}else{p.cursor.checked_sub_months(chrono::Months::new(1))};
        let (key,label,icon)=if next {("calendar-month-next","Next month","ChevronRight")}else{("calendar-month-prev","Previous month","ChevronLeft")};
        header=header.child(crate::dialogs::press(el().key(key).role("button").label(label).help(label).focusable(true)
            .disabled(target.is_none_or(|v|!(1..=9999).contains(&v.year()))).size(32.0,32.0).radius(6.0).hover_fill(t.row)
            .focus_ring(2.0,1.0,t.ink).center().child(crate::shell::icon(s,icon,16.0,t.text)),
            move |s,tx|if let Some(day)=target {go(s,tx,day);}));
        if !next {header=header.child(el().grow(1.0).center().child(text(first.format("%B %Y").to_string()).role("status").font(font(13.0)).color(t.text)));}
    }
    let cell=||el().w(0.0).grow(1.0).h(31.0).center();
    grid=grid.child(header).child(row().w_full().gap(4.0).children(["Su","Mo","Tu","We","Th","Fr","Sa"].into_iter().map(|d|cell().child(text(d).font(font(10.0)).color(t.muted)))));
    for week in 0..6 {
        let mut line=row().w_full().gap(4.0);
        for i in 0..7 {
            let day=start+Duration::days(week*7+i);
            let active=Some(day)==selected;
            let button=cell().key(format!("calendar-date-{day}")).role("button").label(day.format("%A, %B %-d, %Y").to_string())
                .checked(active).focusable(day==p.cursor).disabled(!(1..=9999).contains(&day.year())).radius(6.0)
                .focus_ring(2.0,1.0,t.ink).border(1.0,if day==current {t.ink}else{rune::Color::TRANSPARENT})
                .fill(if active {t.row}else{t.surface}).hover_fill(t.hover)
                .child(text(day.day().to_string()).font(font(12.0)).color(if active {t.ink}else if day.month()==first.month(){t.text}else{t.muted}))
                .on_key(move |s:&mut State,event,tx| {
                    let delta=match event.key {
                        Key::Left=>-1, Key::Right=>1, Key::Up=>-7, Key::Down=>7,
                        Key::Enter=>{if !tx.key_repeat(){choose(s,tx,day);} return true;},
                        _=>return false,
                    };
                    go(s,tx,day+Duration::days(delta));true
                }).on_press(move |s:&mut State,tx:&mut Tx|choose(s,tx,day));
            line=line.child(button);
        }
        grid=grid.child(line);
    }
    grid=grid.child(row().w_full().gap(8.0).justify_end().pt(6.0)
        .child(document::button(s,"calendar-date-today","Today",None,false,move |s,tx|choose(s,tx,current)))
        .child(document::button(s,"calendar-date-cancel","Cancel",None,true,close)));
    col().key("calendar-picker-dialog").role("dialog").label(if p.from {"Choose start date"}else{"Choose end date"})
        .absolute(0.0,0.0).w_full().h_full().pt(64.0).px(24.0).items_end().focus_return(trigger(p.from)).modal_tx(true,close).child(grid)
}
