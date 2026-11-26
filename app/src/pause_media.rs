//! "Also pause media" (spec §2): pause playback when a capture overlay opens,
//! resume it when the capture ends. See `snapjaw_core::media` for what each
//! platform does. Off by default.

use crate::flow;
use crate::state::lock;
use snapjaw_core::media::{self, MediaControl, Paused};
use snapjaw_core::settings::Settings;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

/// Managed by Tauri.
pub struct MediaPause {
    control: Box<dyn MediaControl>,
    /// What the running capture paused.
    paused: Mutex<Option<Paused>>,
    /// The "needs permission / needs playerctl" toast is shown once per run.
    warned: AtomicBool,
}

impl Default for MediaPause {
    fn default() -> Self {
        Self::new(media::platform_media())
    }
}

impl MediaPause {
    pub fn new(control: Box<dyn MediaControl>) -> Self {
        Self {
            control,
            paused: Mutex::new(None),
            warned: AtomicBool::new(false),
        }
    }

    /// Pause if the setting is on. Returns a message to show the user, if any.
    pub fn pause(&self, enabled: bool) -> Option<&'static str> {
        if !enabled {
            return None;
        }
        match self.control.pause() {
            Ok(paused) => {
                tracing::info!(?paused, "media paused for capture");
                *lock(&self.paused) = Some(paused);
                None
            }
            Err(snapjaw_core::Error::MediaUnavailable(hint)) => {
                (!self.warned.swap(true, Ordering::SeqCst)).then_some(hint)
            }
            Err(e) => {
                tracing::warn!(error = %e, "media could not be paused");
                None
            }
        }
    }

    /// What to resume, at most once per pause.
    pub fn take(&self) -> Option<Paused> {
        lock(&self.paused).take()
    }

    pub fn resume(&self, paused: Paused) {
        if let Err(e) = self.control.resume(paused) {
            tracing::warn!(error = %e, "media could not be resumed");
        }
    }
}

/// Called when a capture overlay is about to open (blocking; worker thread).
pub fn pause(app: &AppHandle, settings: &Settings) {
    if let Some(text) = app
        .state::<MediaPause>()
        .pause(settings.capture.pause_media)
    {
        flow::toast(app, text);
    }
}

/// Called whenever a capture ends; resumes on another thread.
pub fn resume(app: &AppHandle) {
    if let Some(paused) = app.state::<MediaPause>().take() {
        let app = app.clone();
        std::thread::spawn(move || app.state::<MediaPause>().resume(paused));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[derive(Default)]
    struct Fake {
        calls: Mutex<Vec<String>>,
        unavailable: bool,
    }

    struct Shared(Arc<Fake>);

    impl MediaControl for Shared {
        fn pause(&self) -> snapjaw_core::Result<Paused> {
            lock(&self.0.calls).push("pause".into());
            if self.0.unavailable {
                return Err(snapjaw_core::Error::MediaUnavailable("needs playerctl"));
            }
            Ok(Paused::Players(vec!["p".into()]))
        }

        fn resume(&self, paused: Paused) -> snapjaw_core::Result<()> {
            lock(&self.0.calls).push(format!("resume {paused:?}"));
            Ok(())
        }
    }

    #[test]
    fn pauses_only_when_enabled_and_resumes_once() {
        let fake = Arc::new(Fake::default());
        let m = MediaPause::new(Box::new(Shared(Arc::clone(&fake))));
        assert_eq!(m.pause(false), None);
        assert!(m.take().is_none());
        assert_eq!(m.pause(true), None);
        let paused = m.take().expect("paused");
        assert!(m.take().is_none(), "resume happens once");
        m.resume(paused);
        assert_eq!(*lock(&fake.calls), vec!["pause", "resume Players(1)"]);
    }

    #[test]
    fn unavailable_warns_once() {
        let fake = Arc::new(Fake {
            unavailable: true,
            ..Fake::default()
        });
        let m = MediaPause::new(Box::new(Shared(fake)));
        assert_eq!(m.pause(true), Some("needs playerctl"));
        assert_eq!(m.pause(true), None);
        assert!(m.take().is_none());
    }
}
