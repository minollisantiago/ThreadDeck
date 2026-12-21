//! Optional local pins. Change one key under an OS lock instead of rewriting a
//! stale window's preferences over newer pins from another window.
use std::{collections::HashSet, fs, io::{Read, Write}, path::Path};
#[derive(Default)] pub struct Pins { pub ids: HashSet<String>, pub error: Option<String>,pub limit_open:bool,opener:String }
impl Pins {
    pub fn new(demo: bool) -> Self { if demo { Self::default() } else { match read(&crate::appearance::state_directory().join("pins.json")) {
        Ok(ids) => Self { ids, ..Default::default() }, Err(error) => Self { error: Some(format!("Pinned threads unavailable: {error}")),..Default::default() }
    } } }
}
pub(crate) fn read(path: &Path) -> Result<HashSet<String>, String> {
    let file = match fs::File::open(path) { Ok(file) => file, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(HashSet::new()), Err(e) => return Err(e.to_string()) };
    let mut bytes = Vec::new(); file.take(1024 * 1024 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() > 1024 * 1024 { return Err("Pinned threads exceed the preference size limit".into()); }
    let mut ids: HashSet<String> = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    ids.retain(|id| crate::identity::valid_id(id)); Ok(ids)
}
pub(crate) fn set(path: &Path, id: &str, pinned: bool) -> Result<HashSet<String>, String> {
    update(path,id,pinned,None).map(|(ids,_)|ids)
}
fn update(path:&Path,id:&str,pinned:bool,project_threads:Option<&HashSet<String>>)->Result<(HashSet<String>,bool),String>{
    if !crate::identity::valid_id(id) { return Err("Invalid pinned thread".into()); }
    let root = path.parent().ok_or("Pinned preference directory unavailable")?; fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let lock = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path.with_extension("lock")).map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?; let mut ids = read(path)?;
    // Count only this project's pins after reading under the lock: two windows
    // cannot both fill its final slot, and other projects have their own budget.
    // Existing over-limit preferences are retained and can always be unpinned.
    if pinned&&!ids.contains(id)&&project_threads.is_some_and(|threads|ids.intersection(threads).count()>=crate::thread_limits::PINS){return Ok((ids,true));}
    if pinned { ids.insert(id.to_owned()); } else { ids.remove(id); }
    let temporary = root.join(format!("pins-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| { let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
        file.write_all(&serde_json::to_vec(&ids)?)?; file.sync_all()?; drop(file); fs::rename(&temporary, path) })();
    if let Err(e) = result { let _ = fs::remove_file(temporary); return Err(e.to_string()); } drop(lock); Ok((ids,false))
}
pub fn sync(s: &mut crate::State) {
    if s.demo { return; }
    match read(&crate::appearance::state_directory().join("pins.json")) { Ok(ids) => { s.pins.ids = ids; s.pins.error = None; }, Err(error) => s.pins.error = Some(format!("Pinned threads unavailable: {error}")) }
}
pub fn toggle(s: &mut crate::State,tx:&mut rune::Tx) {
    let Some(id) = s.thread.clone() else { return; }; toggle_for(s, &id,tx);
}
pub fn toggle_for(s: &mut crate::State, id: &str,tx:&mut rune::Tx) {
    if !crate::identity::valid_id(id) { return; }
    let id = id.to_owned(); let pinned = !s.pins.ids.contains(&id);
    let project=s.projects.iter().find(|p|p.sessions.iter().any(|x|x.thread_id.as_deref()==Some(id.as_str())));
    // Do not guess the channel for a missing/deep-linked session. Unpinning is
    // always available, including for saved threads absent from the inventory.
    if pinned&&project.is_none(){s.pins.error=Some("Project unavailable. Refresh the session list before pinning this thread.".into());return;}
    let project_threads:HashSet<String>=project.into_iter().flat_map(|p|p.sessions.iter().filter_map(|x|x.thread_id.clone())).collect();
    let result=if s.demo{
        let limited=pinned&&s.pins.ids.intersection(&project_threads).count()>=crate::thread_limits::PINS;
        let mut ids=s.pins.ids.clone();if !limited{if pinned{ids.insert(id);}else{ids.remove(&id);}}Ok((ids,limited))
    }else{update(&crate::appearance::state_directory().join("pins.json"),&id,pinned,Some(&project_threads))};
    match result {
        Ok((ids,limited)) => { s.pins.ids = ids; s.pins.error = None;if limited{s.pins.limit_open=true;s.pins.opener=tx.focused().unwrap_or("pin-session").into();tx.focus("dismiss-pin-limit",true);} }, Err(error) => s.pins.error = Some(format!("Could not save pinned thread: {error}"))
    }
}
pub fn modal(s:&crate::State)->rune::El{
    use rune::{col,el,row,text,TextStyle};
    if !s.pins.limit_open{return el();}let t=s.preferences.theme();
    crate::dialogs::overlay("pin-limit-dialog","Pin limit reached",s.pins.opener.clone(),|s,_|s.pins.limit_open=false)
        .on_key_preview(|_:&mut crate::State,e:&rune::KeyEvent,_:&mut rune::Tx|e.mods.cmd||e.mods.alt)
        .child(col().key("pin-limit-panel").w_full().max_w(440.0).padding(24.0).radius(12.0).fill(t.surface).border(1.0,t.rule)
            .child(text("Pin limit reached").font(TextStyle::new(16.0,600.0)).color(t.text).mb(12.0))
            .child(text("You can pin up to 10 sessions per project/channel. Unpin a session in this project before pinning another here. You can still pin sessions in other projects or find any session in search.").font(TextStyle::new(12.0,400.0).lh(19.2)).color(t.muted).w_full().wrap())
            .child(row().w_full().mt(20.0).child(el().grow(1.0)).child(crate::dialogs::press(el().key("dismiss-pin-limit").role("button").label("Got it").focusable(true).min_h(36.0).px(12.0).radius(6.0).border(1.0,t.rule).center().hover_fill(t.hover).focus_ring(2.0,2.0,t.accent)
                .child(text("Got it").font(TextStyle::new(13.0,400.0)).color(t.text)),|s,_|s.pins.limit_open=false))))
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn changing_one_pin_preserves_other_windows_pins_and_supports_unpinning() {
        let root = std::env::temp_dir().join(format!("rune-pins-{}", uuid::Uuid::new_v4())); let path = root.join("pins.json");
        let a = "1580548865910898688"; let b = "1580548865910898689";
        set(&path, a, true).unwrap(); set(&path, b, true).unwrap();
        assert_eq!(read(&path).unwrap().len(), 2); set(&path, a, false).unwrap();
        assert_eq!(read(&path).unwrap(), HashSet::from([b.to_owned()])); assert!(set(&path, "../invalid", true).is_err());
        for entry in fs::read_dir(&root).unwrap() { fs::remove_file(entry.unwrap().path()).unwrap(); } fs::remove_dir(root).unwrap();
    }
    #[test]fn pin_cap_is_atomic_and_does_not_apply_to_other_saved_sets(){
        let root=std::env::temp_dir().join(format!("rune-pin-cap-{}",uuid::Uuid::new_v4()));let path=root.join("pins.json");
        let threads=(0..10).map(|i|format!("1580548865910898{i:03}")).chain(["1580548865910898999".into()]).collect();
        for i in 0..10{assert!(!update(&path,&format!("1580548865910898{i:03}"),true,Some(&threads)).unwrap().1);}
        let bytes=fs::read(&path).unwrap();assert!(update(&path,"1580548865910898999",true,Some(&threads)).unwrap().1);assert_eq!(fs::read(&path).unwrap(),bytes);
        set(&path,"1580548865910898999",true).unwrap();assert_eq!(read(&path).unwrap().len(),11,"Generic sets such as Later are not capped");
        assert_eq!(update(&path,"1580548865910898999",false,Some(&threads)).unwrap().0.len(),10);
        for f in fs::read_dir(&root).unwrap(){fs::remove_file(f.unwrap().path()).unwrap();}fs::remove_dir(root).unwrap();
    }
    #[test]fn each_project_has_an_independent_atomic_pin_budget(){
        let root=std::env::temp_dir().join(format!("rune-project-pins-{}",uuid::Uuid::new_v4()));let path=root.join("pins.json");
        let a:Vec<_>=(0..12).map(|i|format!("1580548865910898{i:03}")).collect();
        let b:Vec<_>=(0..12).map(|i|format!("1590548865910898{i:03}")).collect();
        let a_scope=a.iter().cloned().collect();let b_scope=b.iter().cloned().collect();
        for ids in [&a,&b]{let scope=ids.iter().cloned().collect();for id in &ids[..10]{assert!(!update(&path,id,true,Some(&scope)).unwrap().1);}}
        assert_eq!(read(&path).unwrap().len(),20);
        assert!(update(&path,&a[10],true,Some(&a_scope)).unwrap().1);
        assert!(update(&path,&b[10],true,Some(&b_scope)).unwrap().1);
        update(&path,&a[0],false,Some(&a_scope)).unwrap();
        assert!(update(&path,&b[10],true,Some(&b_scope)).unwrap().1,"Unpinning in A must not free a slot in B");
        assert!(!update(&path,&a[10],true,Some(&a_scope)).unwrap().1);
        assert_eq!(read(&path).unwrap().len(),20);
        // Simulate stale windows racing for the same project's last slot.
        update(&path,&a[1],false,Some(&a_scope)).unwrap();
        let workers:Vec<_>=[a[0].clone(),a[11].clone()].into_iter().map(|id|{let path=path.clone();let scope=a_scope.clone();std::thread::spawn(move||update(&path,&id,true,Some(&scope)).unwrap().1)}).collect();
        assert_eq!(workers.into_iter().map(|w|w.join().unwrap()).filter(|limited|*limited).count(),1);
        assert_eq!(read(&path).unwrap().intersection(&a_scope).count(),10);
        for f in fs::read_dir(&root).unwrap(){fs::remove_file(f.unwrap().path()).unwrap();}fs::remove_dir(root).unwrap();
    }
    #[test]fn limit_dialog_traps_focus_and_does_not_forward_send_shortcuts(){
        let mut s=crate::initial();s.demo=true;s.pins.limit_open=true;
        let mut rt=rune::Runtime::new(s,|s,_|rune::el().w_full().h_full().child(modal(s)),(600.0,400.0),rune::Env::new(true,1.0));
        rt.frame(0.0);rt.update(|_,tx|tx.focus("dismiss-pin-limit",true));rt.frame(0.0);
        for _ in 0..3{rt.key(rune::Key::Tab.into());rt.frame(0.0);assert!(rt.elements().iter().any(|e|e.key.as_deref()==Some("dismiss-pin-limit")&&e.focused));}
        rt.key(rune::KeyEvent{key:rune::Key::Enter,mods:rune::Mods{cmd:true,..Default::default()}});rt.frame(0.0);assert!(rt.state.pins.limit_open);assert!(rt.state.composer.outgoing.is_empty());
        rt.key(rune::Key::Escape.into());rt.frame(0.0);assert!(!rt.state.pins.limit_open);
    }
    #[test]fn demo_toggle_scopes_the_warning_to_the_targets_project(){
        let mut s=crate::initial();s.demo=true;
        s.projects=(0..2).map(|p|crate::client::Project{id:format!("10000000000000010{p}"),name:format!("Project {p}"),sessions:(0..11).map(|i|crate::client::Session{
            id:format!("ses_{p}_{i}"),thread_id:Some(format!("158054886591089{p}{i:03}")),title:format!("Thread {i}"),guild_id:None,status:"idle".into(),updated_at:i,response_at:None,agent_count:0,
        }).collect()}).collect();
        let ids:Vec<Vec<_>>=s.projects.iter().map(|p|p.sessions.iter().map(|x|x.thread_id.clone().unwrap()).collect()).collect();
        let mut rt=rune::Runtime::new(s,|s,_|rune::el().w_full().h_full().child(modal(s)),(600.0,400.0),rune::Env::new(true,1.0));
        for project in &ids{for id in &project[..10]{rt.update(|s,tx|toggle_for(s,id,tx));assert!(!rt.state.pins.limit_open);}}
        assert_eq!(rt.state.pins.ids.len(),20);
        rt.update(|s,tx|toggle_for(s,&ids[0][10],tx));assert!(rt.state.pins.limit_open);assert!(!rt.state.pins.ids.contains(&ids[0][10]));
        rt.update(|s,tx|{s.pins.limit_open=false;toggle_for(s,&ids[0][0],tx);toggle_for(s,&ids[1][10],tx);});
        assert!(rt.state.pins.limit_open,"Freeing a slot in the other project must not bypass the warning");
        rt.update(|s,tx|{s.pins.limit_open=false;toggle_for(s,&ids[0][10],tx);});
        assert!(!rt.state.pins.limit_open);assert!(rt.state.pins.ids.contains(&ids[0][10]));assert_eq!(rt.state.pins.ids.len(),20);
    }
    #[test]fn missing_project_prevents_new_pins_but_never_prevents_unpinning(){
        let mut s=crate::initial();s.demo=true;s.projects.clear();let id="1580548865910898688";s.pins.ids.insert(id.into());
        let mut rt=rune::Runtime::new(s,|_,_|rune::el(),(600.0,400.0),rune::Env::new(true,1.0));
        rt.update(|s,tx|toggle_for(s,id,tx));assert!(!rt.state.pins.ids.contains(id));
        rt.update(|s,tx|toggle_for(s,id,tx));assert!(!rt.state.pins.ids.contains(id));assert!(rt.state.pins.error.as_deref().unwrap().contains("Project unavailable"));
    }
}
