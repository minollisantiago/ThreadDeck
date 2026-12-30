//! Dedicated Rune window. Untrusted app pages never enter the chat process.
#![forbid(unsafe_code)]
#![cfg_attr(target_os="windows",windows_subsystem="windows")]
#[path="../appearance.rs"] mod appearance;
#[cfg(windows)] #[path="../typography.rs"] mod typography;
#[cfg(windows)] #[path="../window_edge.rs"] mod window_chrome;
#[path="../app_preview/mod.rs"] mod app_preview;
fn main(){
    #[cfg(windows)]if let Err(error)=app_preview::run(){eprintln!("Local app preview: {error}");std::process::exit(1);}
    #[cfg(not(windows))]{eprintln!("Local app preview currently requires Windows WebView2");std::process::exit(1);}
}
