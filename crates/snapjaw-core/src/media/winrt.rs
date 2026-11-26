//! Windows 10 1809+: the system media sessions (`Windows.Media.Control`). Only
//! sessions that are playing are paused, and only those are resumed.
//! (Compile-unverified on Windows when this plan was written.)

use super::{MediaControl, Paused};
use crate::error::{Error, Result};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};

pub struct MediaSessions;

fn win(e: windows::core::Error) -> Error {
    Error::Media(format!("HRESULT {:#010x}", e.code().0))
}

fn manager() -> Result<Manager> {
    Manager::RequestAsync().map_err(win)?.join().map_err(win)
}

impl MediaControl for MediaSessions {
    fn pause(&self) -> Result<Paused> {
        let mut paused = Vec::new();
        for session in &manager()?.GetSessions().map_err(win)? {
            let playing = session
                .GetPlaybackInfo()
                .and_then(|i| i.PlaybackStatus())
                .is_ok_and(|s| s == Status::Playing);
            if !playing {
                continue;
            }
            let done = session
                .TryPauseAsync()
                .and_then(|op| op.join())
                .unwrap_or(false);
            if done && let Ok(id) = session.SourceAppUserModelId() {
                paused.push(id.to_string_lossy());
            }
        }
        Ok(if paused.is_empty() {
            Paused::Nothing
        } else {
            Paused::Players(paused)
        })
    }

    fn resume(&self, paused: Paused) -> Result<()> {
        let Paused::Players(ids) = paused else {
            return Ok(());
        };
        for session in &manager()?.GetSessions().map_err(win)? {
            let ours = session
                .SourceAppUserModelId()
                .is_ok_and(|id| ids.contains(&id.to_string_lossy()));
            if ours {
                let _ = session.TryPlayAsync().and_then(|op| op.join());
            }
        }
        Ok(())
    }
}
