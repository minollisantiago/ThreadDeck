//! Narrow safe boundary for documented Windows Shell APIs. The client keeps
//! `forbid(unsafe_code)`; only this adapter owns native pointer/COM lifetimes.
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(windows)]
pub mod regional;
pub const ID: &str = "ThreadDeck.Rust";
/// Validate the exact Rune-owned child container before embedding another process.
/// This never reparents an arbitrary top-level window or changes its styles.
#[cfg(windows)]
pub fn html_parent_bounds(handle:isize,parent_pid:u32)->Result<(u32,u32),String>{
    use windows::Win32::{Foundation::{HWND,RECT},UI::WindowsAndMessaging::{IsWindow,GetWindowThreadProcessId,GetClassNameW,GetClientRect}};
    if handle<=0||parent_pid==0{return Err("Invalid HTML embedding parent".into());}
    // HWND is only inspected, never owned or destroyed by this adapter. Validate
    // liveness, process ownership and the framework's container class every time.
    unsafe{
        let hwnd=HWND(handle as *mut _);if !IsWindow(Some(hwnd)).as_bool(){return Err("HTML embedding parent is no longer available".into());}
        let mut pid=0;GetWindowThreadProcessId(hwnd,Some(&mut pid));
        let mut name=[0u16;128];let len=GetClassNameW(hwnd,&mut name);
        if pid!=parent_pid||len<=0||String::from_utf16_lossy(&name[..len as usize])!="RuneNativeViewContainer"{return Err("HTML parent is not the expected Rune process container".into());}
        let mut rect=RECT::default();GetClientRect(hwnd,&mut rect).map_err(|e|e.to_string())?;
        let(w,h)=(rect.right-rect.left,rect.bottom-rect.top);
        if !(1..=32768).contains(&w)||!(1..=32768).contains(&h){return Err("HTML embedding parent has no usable bounds".into());}
        Ok((w as u32,h as u32))
    }
}
#[cfg(any(windows, test))]
fn managed(description: &str) -> bool { matches!(description, "ThreadDeck Rune prototype - native GPU client" | "ThreadDeck Rust client - native GPU") }

pub fn initialize() -> Result<(), String> {
    #[cfg(windows)] {
        use windows::{core::HSTRING, Win32::{System::Com::CoTaskMemFree, UI::Shell::{GetCurrentProcessExplicitAppUserModelID, SetCurrentProcessExplicitAppUserModelID}}};
        // SAFETY: Windows copies this live UTF-16 string during the call. The
        // getter's documented COM allocation is freed exactly once afterwards.
        unsafe {
            SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(ID)).map_err(|e| e.to_string())?;
            let value = GetCurrentProcessExplicitAppUserModelID().map_err(|e| e.to_string())?;
            let actual = value.to_string(); CoTaskMemFree(Some(value.0.cast()));
            if actual.map_err(|e| e.to_string())? != ID { return Err("Windows taskbar identity did not match".into()); }
        }
    }
    Ok(())
}

#[cfg(windows)]
pub fn set_shortcut(path: &std::path::Path) -> Result<(), String> {
    use windows::{core::{BSTR, GUID, HSTRING, Interface}, Win32::{Foundation::PROPERTYKEY,
        System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, STGM_READWRITE, StructuredStorage::PROPVARIANT},
        UI::Shell::{IShellLinkW, PropertiesSystem::IPropertyStore, ShellLink, SLGP_RAWPATH}}};
    if path.extension().is_none_or(|extension| !extension.eq_ignore_ascii_case("lnk")) { return Err("Only an existing managed .lnk shortcut can be updated".into()); }
    let current = std::env::current_exe().and_then(std::fs::canonicalize).map_err(|e| e.to_string())?;
    // SAFETY: This short-lived CLI runs on its own STA. COM interfaces and their
    // allocations are scoped before the matching CoUninitialize destructor.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(|e| e.to_string())?;
        struct Com; impl Drop for Com { fn drop(&mut self) { unsafe { CoUninitialize(); } } } let _com = Com;
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        let persist: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        let filename = HSTRING::from(path.as_os_str()); persist.Load(&filename, STGM_READWRITE).map_err(|e| e.to_string())?;
        let mut description = [0u16; 1024]; link.GetDescription(&mut description).map_err(|e| e.to_string())?;
        let description = String::from_utf16_lossy(&description[..description.iter().position(|c| *c == 0).unwrap_or(description.len())]);
        if !managed(&description) { return Err("Refusing to update an unmanaged shortcut".into()); }
        let mut target = [0u16; 32768]; link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).map_err(|e| e.to_string())?;
        let target = String::from_utf16_lossy(&target[..target.iter().position(|c| *c == 0).unwrap_or(target.len())]);
        let target = std::fs::canonicalize(target).map_err(|e| e.to_string())?;
        if !target.as_os_str().eq_ignore_ascii_case(current.as_os_str()) { return Err("Refusing shortcut identity update: target is not this Rust executable".into()); }
        let store: IPropertyStore = link.cast().map_err(|e| e.to_string())?;
        // Documented PKEY_AppUserModel_ID, shared by the native process and toast sender.
        let key = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
        store.SetValue(&key, &PROPVARIANT::from(ID)).map_err(|e| e.to_string())?;
        store.Commit().map_err(|e| e.to_string())?; persist.Save(&filename, true).map_err(|e| e.to_string())?;
        let saved = store.GetValue(&key).map_err(|e| e.to_string())?;
        if BSTR::try_from(&saved).map_err(|e| e.to_string())?.to_string() != ID { return Err("Shortcut identity verification failed".into()); }
    }
    Ok(())
}
#[cfg(not(windows))]
pub fn set_shortcut(_: &std::path::Path) -> Result<(), String> { Err("Native shortcut identity is Windows-only".into()) }
#[cfg(test)] mod tests {
    #[test] fn only_known_native_shortcut_descriptions_are_managed() {
        assert!(super::managed("ThreadDeck Rust client - native GPU")); assert!(super::managed("ThreadDeck Rune prototype - native GPU client"));
        assert!(!super::managed("ThreadDeck")); assert!(!super::managed("Start Kimaki, the WSL dashboard and the Windows ThreadDeck app"));
    }
}
