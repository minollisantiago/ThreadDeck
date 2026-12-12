//! Keep the client unsafe-free. Rune provides Linux identity; Windows Shell
//! calls are confined to a tiny safe adapter (no raw HWND hooks/subclassing).
pub const ID: &str = "ThreadDeck.Rust";
const PROTOCOL: &str = "THREADDECK_RUST_SHORTCUT_IDENTITY_V1";
pub fn initialize() -> Result<(), String> {
    rune::set_app_id(ID);
    #[cfg(windows)] { threaddeck_native_windows::initialize()?; }
    Ok(())
}
pub fn command_line() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--taskbar-self-test"] {
        if !cfg!(windows) { eprintln!("Windows taskbar identity verification is Windows-only"); std::process::exit(1); }
        if let Err(error) = initialize() { eprintln!("Taskbar identity failed: {error}"); std::process::exit(1); }
        println!("{PROTOCOL}: verified process AppUserModelID: {ID}"); return true;
    }
    let Some(path) = args.iter().find_map(|arg| arg.strip_prefix("--set-shortcut-identity=")) else { return false; };
    let result = if args.len() == 1 {
        #[cfg(windows)] { threaddeck_native_windows::set_shortcut(std::path::Path::new(path)) }
        #[cfg(not(windows))] { let _ = path; Err::<(), String>("Native shortcut identity is Windows-only".into()) }
    } else { Err("Shortcut identity mode does not accept application/startup arguments".into()) };
    if let Err(error) = result { eprintln!("Shortcut identity update failed: {error}"); std::process::exit(1); }
    println!("{PROTOCOL}: verified managed shortcut AppUserModelID: {ID}"); true
}
