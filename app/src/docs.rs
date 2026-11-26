//! Captures open in an editor or the preview ("docs"), kept in memory by id. The
//! editor gets the pixels over `snapjaw://localhost/doc/<id>/image`.

use crate::state::lock;
use image::RgbaImage;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Longest a history command waits for a capture's history entry to be written.
pub const HISTORY_WAIT: Duration = Duration::from_secs(20);

pub struct Doc {
    pub image: Arc<RgbaImage>,
    /// The history row this capture belongs to, if history was on.
    pub history_id: Option<i64>,
    /// File name without extension, used by Save.
    pub file_stem: String,
    /// Set by the first Save / Save As; later Saves overwrite this file.
    pub saved_path: Option<PathBuf>,
    /// The editor's vector document (JSON), as last stored.
    pub annotations: Option<String>,
    pub notes: String,
    /// The history entry is still being written (it is written after the window
    /// opens, so the window is not held up by PNG encoding). `history_id` is final
    /// once this is `false`; read it through `Docs::history_id`.
    pub history_pending: bool,
    /// When the doc was created, for latency logs.
    pub created: Instant,
}

impl Doc {
    pub fn new(image: Arc<RgbaImage>, history_id: Option<i64>, file_stem: String) -> Self {
        Self {
            image,
            history_id,
            file_stem,
            saved_path: None,
            annotations: None,
            notes: String::new(),
            history_pending: false,
            created: Instant::now(),
        }
    }
}

#[derive(Default)]
pub struct Docs {
    next: AtomicU64,
    map: Mutex<HashMap<u64, Doc>>,
    /// Signalled when a pending history entry is settled.
    settled: Condvar,
}

impl Docs {
    pub fn insert(&self, doc: Doc) -> u64 {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        lock(&self.map).insert(id, doc);
        id
    }

    pub fn with<R>(&self, id: u64, f: impl FnOnce(&mut Doc) -> R) -> Option<R> {
        lock(&self.map).get_mut(&id).map(f)
    }

    pub fn remove(&self, id: u64) -> Option<Doc> {
        let doc = lock(&self.map).remove(&id);
        self.settled.notify_all();
        doc
    }

    /// The doc's history id once its history entry is settled (waits up to
    /// `wait`). `None` when the doc is gone. Commands that change or delete the
    /// history entry use this, so they never miss an entry still being written.
    pub fn history_id(&self, id: u64, wait: Duration) -> Option<Option<i64>> {
        let guard = lock(&self.map);
        let (guard, _) = self
            .settled
            .wait_timeout_while(guard, wait, |map| {
                map.get(&id).is_some_and(|d| d.history_pending)
            })
            .unwrap_or_else(|p| p.into_inner());
        guard.get(&id).map(|d| d.history_id)
    }

    /// The history entry of doc `id` was written (`Some`) or failed (`None`).
    /// Returns `false` when the doc is already gone.
    pub fn settle_history(&self, id: u64, history_id: Option<i64>) -> bool {
        let found = self
            .with(id, |d| {
                d.history_id = history_id;
                d.history_pending = false;
            })
            .is_some();
        self.settled.notify_all();
        found
    }

    pub fn image(&self, id: u64) -> Option<Arc<RgbaImage>> {
        self.with(id, |d| Arc::clone(&d.image))
    }

    /// The open doc showing history row `history_id`, if any.
    pub fn find_history(&self, history_id: i64) -> Option<u64> {
        lock(&self.map)
            .iter()
            .find(|(_, d)| d.history_id == Some(history_id))
            .map(|(id, _)| *id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn doc(history_id: Option<i64>) -> Doc {
        Doc::new(
            Arc::new(RgbaImage::from_pixel(3, 2, Rgba([1, 2, 3, 255]))),
            history_id,
            "shot".into(),
        )
    }

    #[test]
    fn insert_with_find_and_remove() {
        let docs = Docs::default();
        let a = docs.insert(doc(Some(7)));
        let b = docs.insert(doc(None));
        assert_ne!(a, b);
        assert_eq!(docs.find_history(7), Some(a));
        assert_eq!(docs.find_history(8), None);
        docs.with(b, |d| d.notes = "n".into());
        assert_eq!(docs.with(b, |d| d.notes.clone()).as_deref(), Some("n"));
        assert_eq!(docs.image(a).map(|i| i.dimensions()), Some((3, 2)));
        assert!(docs.remove(a).is_some());
        assert!(docs.with(a, |_| ()).is_none());
        assert!(docs.image(a).is_none());
    }

    #[test]
    fn history_id_waits_for_a_pending_entry() {
        let docs = Arc::new(Docs::default());
        let mut pending = doc(None);
        pending.history_pending = true;
        let id = docs.insert(pending);
        assert_eq!(
            docs.history_id(id, Duration::from_millis(10)),
            Some(None),
            "times out with the current value"
        );
        let writer = {
            let docs = Arc::clone(&docs);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                assert!(docs.settle_history(id, Some(42)));
            })
        };
        assert_eq!(docs.history_id(id, HISTORY_WAIT), Some(Some(42)));
        writer.join().unwrap();
        assert_eq!(docs.find_history(42), Some(id));
    }

    #[test]
    fn history_id_does_not_wait_when_settled_or_gone() {
        let docs = Docs::default();
        let id = docs.insert(doc(Some(7)));
        let t = Instant::now();
        assert_eq!(docs.history_id(id, HISTORY_WAIT), Some(Some(7)));
        assert_eq!(docs.history_id(id + 1, HISTORY_WAIT), None);
        assert!(t.elapsed() < Duration::from_secs(1));
        assert!(!docs.settle_history(id + 1, Some(1)));
    }
}
