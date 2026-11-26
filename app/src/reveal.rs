//! Open a folder, reveal a file, or open a URL (macOS System Settings panes) with
//! the operating system's own tool. Paths are never logged.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Show the file selected in its folder.
    Select(PathBuf),
    /// Open a folder (or file) with the default app.
    Open(PathBuf),
    Url(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    MacOs,
    Windows,
    Linux,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Os::MacOs
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

pub fn command(os: Os, target: &Target) -> (&'static str, Vec<OsString>) {
    match (os, target) {
        (Os::MacOs, Target::Select(p)) => ("open", vec!["-R".into(), p.into()]),
        (Os::MacOs, Target::Open(p)) => ("open", vec![p.into()]),
        (Os::MacOs, Target::Url(u)) => ("open", vec![u.into()]),
        (Os::Windows, Target::Select(p)) => {
            let mut arg = OsString::from("/select,");
            arg.push(p);
            ("explorer", vec![arg])
        }
        (Os::Windows, Target::Open(p)) => ("explorer", vec![p.into()]),
        (Os::Windows, Target::Url(u)) => ("explorer", vec![u.into()]),
        // Linux file managers have no common "select" flag: open the folder.
        (Os::Linux, Target::Select(p)) => (
            "xdg-open",
            vec![
                p.parent()
                    .map_or_else(|| p.clone(), Path::to_path_buf)
                    .into(),
            ],
        ),
        (Os::Linux, Target::Open(p)) => ("xdg-open", vec![p.into()]),
        (Os::Linux, Target::Url(u)) => ("xdg-open", vec![u.into()]),
    }
}

pub fn run(target: &Target) -> std::io::Result<()> {
    let (program, args) = command(Os::current(), target);
    let mut child = std::process::Command::new(program).args(args).spawn()?;
    // Reap the helper so it does not linger as a zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn commands_per_platform() {
        let file = PathBuf::from("/shots/a.png");
        let dir = PathBuf::from("/shots");
        assert_eq!(
            command(Os::MacOs, &Target::Select(file.clone())),
            ("open", args(&["-R", "/shots/a.png"]))
        );
        assert_eq!(
            command(Os::MacOs, &Target::Open(dir.clone())),
            ("open", args(&["/shots"]))
        );
        assert_eq!(
            command(
                Os::MacOs,
                &Target::Url("x-apple.systempreferences:x".into())
            ),
            ("open", args(&["x-apple.systempreferences:x"]))
        );
        assert_eq!(
            command(Os::Windows, &Target::Select(file.clone())),
            ("explorer", args(&["/select,/shots/a.png"]))
        );
        assert_eq!(
            command(Os::Windows, &Target::Open(dir.clone())),
            ("explorer", args(&["/shots"]))
        );
        assert_eq!(
            command(Os::Linux, &Target::Select(file)),
            ("xdg-open", args(&["/shots"]))
        );
        assert_eq!(
            command(Os::Linux, &Target::Open(dir)),
            ("xdg-open", args(&["/shots"]))
        );
    }
}
