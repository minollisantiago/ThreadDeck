use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=../../electron/ThreadDeck.ico");
    println!("cargo:rerun-if-changed=app.rc");
    // build-windows.sh provides llvm-mingw on PATH for the desktop and preview binaries.
    if env::var("TARGET").as_deref() != Ok("x86_64-pc-windows-gnu") {
        return;
    }
    let icon = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app-icon.o");
    let status = Command::new("x86_64-w64-mingw32-windres")
        .args(["-i", "app.rc", "-O", "coff", "-o"])
        .arg(&icon)
        .status()
        .expect("run windres from the Windows cross toolchain");
    assert!(status.success(), "compile ThreadDeck icon resource");
    println!("cargo:rustc-link-arg-bins={}", icon.display());
}
