// Compile the icon, DPI manifest and version with the installed Windows SDK.
#[cfg(windows)]
fn main() {
    use std::{env, path::PathBuf, process::Command};
    for file in ["Minazuki.ico", "Minazuki.rc", "Minazuki.manifest"] {
        println!("cargo:rerun-if-changed=app/{file}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("Minazuki.res");
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = std::fs::read_dir(kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("x64/rc.exe"))
        .filter(|p| p.exists())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    let result = Command::new(rc)
        .current_dir("app")
        .args(["/nologo", "/fo"])
        .arg(&out)
        .arg("Minazuki.rc")
        .status()
        .expect("Install the Windows 10 or 11 SDK");
    assert!(result.success(), "Could not compile app resources");
    println!("cargo:rustc-link-arg-bin=Minazuki={}", out.display());
}
#[cfg(not(windows))]
fn main() {}
