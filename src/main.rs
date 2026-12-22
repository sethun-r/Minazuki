#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod host;
#[cfg(windows)]
fn main() {
    let quiet = std::env::args_os().any(|a| a == "--startup");
    if let Err(err) = host::run(quiet) {
        host::log(&format!("{err:#}"));
        if !quiet && !std::env::args_os().any(|a| a == "--exit") {
            host::alert(&format!("{err:#}"))
        }
        std::process::exit(1);
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Minazuki needs Windows 10 or 11 and WebView2.")
}
