//! One window only: a second start hands its symbol to the first.
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

pub fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("hyperv-nativa.sock"))
}

/// true: there was one open, and it has it
pub fn hand_over(symbol: &str) -> bool {
    let Some(mut s) = path().and_then(|p| UnixStream::connect(p).ok()) else { return false };
    if s.write_all(symbol.as_bytes()).is_err() {
        return false;
    }
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        let _ = std::process::Command::new("hyprctl").args(["dispatch", r#"hl.dsp.focus({ window = "class:hyperv-nativa" })"#]).stdout(std::process::Stdio::null()).status();
    }
    true
}
