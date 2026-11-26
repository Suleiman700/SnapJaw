//! Linux: MPRIS players through the `playerctl` command-line program.
//! Compiled everywhere so the parsing can be tested.

use super::{MediaControl, Paused};
use crate::error::{Error, Result};
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub const INSTALL_HINT: &str = "\"Also pause media\" needs playerctl. Install it with your package manager (for example: sudo apt install playerctl).";

const EXTRA_DIRS: [&str; 3] = ["/usr/bin", "/usr/local/bin", "/snap/bin"];

pub struct Playerctl {
    program: PathBuf,
}

impl Playerctl {
    pub fn new() -> Self {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let program = std::env::split_paths(&path)
            .chain(EXTRA_DIRS.iter().map(PathBuf::from))
            .map(|d| d.join("playerctl"))
            .find(|p| p.is_file())
            .unwrap_or_else(|| PathBuf::from("playerctl"));
        Self { program }
    }

    pub fn with_program(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }

    fn output(&self, args: &[&str]) -> Result<std::process::Output> {
        Command::new(&self.program)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied => {
                    Error::MediaUnavailable(INSTALL_HINT)
                }
                _ => Error::Io(e),
            })
    }
}

impl Default for Playerctl {
    fn default() -> Self {
        Self::new()
    }
}

/// The argument list asking every player for `<instance>\t<status>`.
pub const STATUS_ARGS: [&str; 4] = [
    "--all-players",
    "--format",
    "{{playerInstance}}\t{{status}}",
    "status",
];

/// Players reported as `Playing` by `STATUS_ARGS` output.
pub fn playing_players(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(_, status)| status.trim() == "Playing")
        .map(|(name, _)| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

impl MediaControl for Playerctl {
    fn pause(&self) -> Result<Paused> {
        // Exits non-zero with "No players found" when nothing is open.
        let out = self.output(&STATUS_ARGS)?;
        let playing = playing_players(&String::from_utf8_lossy(&out.stdout));
        let mut paused = Vec::new();
        for name in playing {
            if self
                .output(&["--player", &name, "pause"])
                .is_ok_and(|o| o.status.success())
            {
                paused.push(name);
            }
        }
        Ok(if paused.is_empty() {
            Paused::Nothing
        } else {
            Paused::Players(paused)
        })
    }

    fn resume(&self, paused: Paused) -> Result<()> {
        if let Paused::Players(names) = paused {
            for name in names {
                let _ = self.output(&["--player", &name, "play"]);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_playing_players() {
        let out = "spotify\tPlaying\nfirefox.instance_1_23\tPaused\nvlc\tPlaying\n\tPlaying\nbroken line\n";
        assert_eq!(playing_players(out), vec!["spotify", "vlc"]);
        assert!(playing_players("No players found").is_empty());
    }

    #[test]
    fn missing_program_reports_the_install_hint() {
        let p = Playerctl::with_program("/nonexistent/snapjaw-no-playerctl");
        assert!(matches!(
            p.pause(),
            Err(Error::MediaUnavailable(INSTALL_HINT))
        ));
        assert!(p.resume(Paused::Nothing).is_ok());
    }
}
