//! Sidebar membership only. Finder, badges and history retain the full inventory.
//! Mirrors main's thread-window.ts/view.ts without status-based overflow slots.
use crate::{State,appearance::Filter,client::Session};
use std::collections::HashSet;
pub const ALL:usize=30;
pub const PINS:usize=10;
pub struct Selection{all:HashSet<String>,active_pins:HashSet<String>}
fn newest(a:&&Session,b:&&Session)->std::cmp::Ordering{b.updated_at.cmp(&a.updated_at).then_with(||a.id.cmp(&b.id))}
impl Selection{
    pub fn new(s:&State)->Self{
        let pinned=|x:&&Session|x.thread_id.as_ref().is_some_and(|id|s.pins.ids.contains(id));
        let later=|x:&&Session|x.thread_id.as_ref().is_some_and(|id|crate::later::contains(s,id));
        let active_pins=s.projects.iter().flat_map(|p|{
            let mut pins:Vec<_>=p.sessions.iter().filter(|x|pinned(x)&&!later(x)).collect();pins.sort_by(newest);
            pins.into_iter().take(PINS).filter_map(|x|x.thread_id.clone())
        }).collect();
        let mut all=HashSet::new();
        if s.preferences.filter==Filter::All{for project in &s.projects{
            let mut rows:Vec<_>=project.sessions.iter().filter(|x|x.thread_id.is_some() && !crate::retention::hidden(s,x)).collect();
            rows.sort_by(|a,b|(pinned(b)||later(b)).cmp(&(pinned(a)||later(a))).then_with(||newest(a,b)));
            all.extend(rows.into_iter().take(ALL).filter_map(|x|x.thread_id.clone()));
        }}
        Self{all,active_pins}
    }
    pub fn active(&self,s:&State,x:&Session)->bool{
        let Some(id) = &x.thread_id else { return false; };
        if crate::later::contains(s, id) {
            return s.chat_header.connected() && (x.agent_count > 0 || x.status == "working");
        }
        !s.chat_header.connected() || x.agent_count > 0 || x.status != "idle"
            || crate::shell::unread(s, x) || s.thread.as_ref() == Some(id) || self.active_pins.contains(id)
    }
    pub fn visible(&self,s:&State,x:&Session)->bool{
        if crate::retention::hidden(s,x) { return false; }
        let Some(id)=&x.thread_id else{return false;};
        match s.preferences.filter{
            Filter::All=>self.all.contains(id),Filter::Active=>self.active(s,x),
            Filter::Later=>crate::later::contains(s,id),
            Filter::Working=>s.chat_header.connected()&&x.agent_count>0,
            Filter::Attention=>crate::shell::unread(s,x)||s.chat_header.connected()&&["input","permission","error"].contains(&x.status.as_str()),
            Filter::Recent=>std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).is_ok_and(|now|now.as_millis().saturating_sub(x.updated_at as u128)<24*60*60*1000),
        }
    }
}
#[cfg(test)]mod tests{
    use super::*;
    fn fixture()->State{
        let mut s=crate::initial();s.demo=true;s.thread=None;
        let sessions=(0..50).map(|i|Session{id:format!("ses_{i:02}"),thread_id:Some(format!("1580548865910898{i:03}")),title:format!("Session {i}"),guild_id:None,status:"idle".into(),updated_at:i,response_at:None,agent_count:0}).collect();
        s.projects=vec![crate::client::Project{id:"100000000000000100".into(),name:"Fixture".into(),sessions}];s
    }
    fn connect(s: &mut State) {
        let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()as u64;
        s.chat_header.accept_snapshot(&crate::client::Snapshot{checked_at:None,attention_available:true,projects:vec![],health:Some("connected".into()),last_success_at:Some(now)},0.0);
    }
    #[test]fn all_uses_thirty_slots_protects_saved_rows_and_leaves_search_inventory_intact(){
        let mut s=fixture();s.preferences.filter=Filter::All;let oldest=s.projects[0].sessions[0].thread_id.clone().unwrap();s.pins.ids.insert(oldest.clone());
        let selected=Selection::new(&s);assert_eq!(selected.all.len(),30);assert!(selected.all.contains(&oldest));assert!(!selected.visible(&s,&s.projects[0].sessions[1]));assert_eq!(s.projects[0].sessions.len(),50);
        for x in &s.projects[0].sessions{s.pins.ids.insert(x.thread_id.clone().unwrap());}
        let selected=Selection::new(&s);assert_eq!(selected.all.len(),30);assert!(!selected.all.contains(&oldest),"Protected rows never create overflow slots");
    }
    #[test]fn legacy_pin_flags_survive_but_only_newest_ten_keep_idle_threads_active(){
        let mut s=fixture();
        connect(&mut s);
        for x in &s.projects[0].sessions{s.pins.ids.insert(x.thread_id.clone().unwrap());}
        let selected=Selection::new(&s);assert_eq!(s.projects[0].sessions.iter().filter(|x|selected.active(&s,x)).count(),10);assert_eq!(s.pins.ids.len(),50);
        s.thread=s.projects[0].sessions[0].thread_id.clone();assert!(selected.active(&s,&s.projects[0].sessions[0]),"Selected idle thread is still reachable");
    }
    #[test]fn later_appears_in_active_only_during_verified_work(){
        let mut s=fixture();
        s.preferences.filter=Filter::Active;
        let id=s.projects[0].sessions[0].thread_id.clone().unwrap();
        s.thread=Some(id.clone());
        s.pins.ids.insert(id.clone());
        s.later.borrow_mut().ids.insert(id);
        let selected=Selection::new(&s);
        let visible=|s:&State|selected.visible(s,&s.projects[0].sessions[0]);
        connect(&mut s);
        assert!(!visible(&s),"Pinning and selecting an idle Later thread do not make it active");
        s.projects[0].sessions[0].status="working".into();
        s.projects[0].sessions[0].agent_count=1;
        assert!(visible(&s),"Working Later thread missing from Active");
        s.chat_header.invalidate();
        assert!(!visible(&s),"Stale work should not override Later");
        connect(&mut s);
        s.projects[0].sessions[0].status="idle".into();
        s.projects[0].sessions[0].agent_count=0;
        assert!(!visible(&s));
        s.preferences.filter=Filter::Later;
        assert!(visible(&s));
    }
    #[test]fn each_projects_newest_ten_non_later_pins_remain_active(){
        let mut s=fixture();let mut second=s.projects[0].clone();second.id="100000000000000101".into();
        for (i,x) in second.sessions.iter_mut().enumerate(){x.id=format!("other_{i:02}");x.thread_id=Some(format!("1590548865910898{i:03}"));x.updated_at+=100;}
        s.projects.push(second);
        connect(&mut s);
        for p in &s.projects{for x in &p.sessions{s.pins.ids.insert(x.thread_id.clone().unwrap());}}
        s.later.borrow_mut().ids.insert(s.projects[1].sessions[49].thread_id.clone().unwrap());
        let selected=Selection::new(&s);
        for p in &s.projects{assert_eq!(p.sessions.iter().filter(|x|selected.active(&s,x)).count(),10);}
        assert!(!selected.active(&s,&s.projects[0].sessions[39]));assert!(selected.active(&s,&s.projects[0].sessions[40]));
        assert!(selected.active(&s,&s.projects[1].sessions[39]));assert!(!selected.active(&s,&s.projects[1].sessions[49]));
        assert_eq!(s.pins.ids.len(),100,"Saved flags are not deleted by Active membership");
        s.preferences.filter=Filter::All;assert_eq!(Selection::new(&s).all.len(),60,"All keeps its separate thirty-row budget per project");
    }
}
