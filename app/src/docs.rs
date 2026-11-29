//! Captures open in an editor or the preview ("docs"), kept in memory by id. The
//! editor gets the pixels over `snapjaw://localhost/doc/<id>/image`, and those of
//! captures added to it over `.../doc/<id>/part/<number>`.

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
    /// The capture's pixels per desktop unit, when known (not for history items).
    pub scale: Option<f64>,
    /// Captures added in the editor ("Add capture"), by number.
    pub parts: Vec<DocPart>,
    /// The number the next added capture gets (above any its history entry used).
    pub next_part: u32,
}

/// A capture added to a doc in the editor.
pub struct DocPart {
    /// The number the annotation document refers to it by.
    pub key: u32,
    pub image: Arc<RgbaImage>,
    /// Pixels per desktop unit, when known.
    pub scale: Option<f64>,
    /// Already stored in the doc's history entry.
    pub stored: bool,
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
            scale: None,
            parts: Vec::new(),
            next_part: 1,
        }
    }

    /// Add a capture; returns its number.
    pub fn add_part(&mut self, image: Arc<RgbaImage>, scale: Option<f64>) -> u32 {
        let key = self.next_part.max(1);
        self.next_part = key + 1;
        self.parts.push(DocPart {
            key,
            image,
            scale,
            stored: false,
        });
        key
    }

    /// Added captures among `shown` that the history entry does not have yet.
    pub fn unstored(&self, shown: &[u32]) -> Vec<(u32, Arc<RgbaImage>)> {
        self.parts
            .iter()
            .filter(|p| !p.stored && shown.contains(&p.key))
            .map(|p| (p.key, Arc::clone(&p.image)))
            .collect()
    }

    pub fn mark_stored(&mut self, keys: &[u32]) {
        for p in self.parts.iter_mut().filter(|p| keys.contains(&p.key)) {
            p.stored = true;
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

    /// Pixels of capture `key` added to doc `id`.
    pub fn part(&self, id: u64, key: u32) -> Option<Arc<RgbaImage>> {
        self.with(id, |d| {
            d.parts
                .iter()
                .find(|p| p.key == key)
                .map(|p| Arc::clone(&p.image))
        })
        .flatten()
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

    fn pixels(w: u32) -> Arc<RgbaImage> {
        Arc::new(RgbaImage::from_pixel(w, 1, Rgba([0, 0, 0, 255])))
    }

    #[test]
    fn added_captures_get_fresh_numbers() {
        let docs = Docs::default();
        let id = docs.insert(doc(None));
        let a = docs.with(id, |d| d.add_part(pixels(1), Some(2.0))).unwrap();
        let b = docs.with(id, |d| d.add_part(pixels(2), None)).unwrap();
        assert_eq!((a, b), (1, 2));
        assert_eq!(docs.part(id, b).map(|p| p.width()), Some(2));
        assert!(docs.part(id, 9).is_none());
        // A history doc continues after the numbers its entry already used.
        let reopened = docs.insert(Doc {
            next_part: 6,
            ..doc(Some(3))
        });
        assert_eq!(
            docs.with(reopened, |d| d.add_part(pixels(1), None)),
            Some(6)
        );
    }

    #[test]
    fn only_shown_unstored_parts_are_written() {
        let mut d = doc(Some(1));
        let a = d.add_part(pixels(1), None);
        let b = d.add_part(pixels(2), None);
        let c = d.add_part(pixels(3), None);
        d.parts.iter_mut().find(|p| p.key == c).unwrap().stored = true;
        let todo: Vec<u32> = d
            .unstored(&[b, c, 42])
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(todo, [b]);
        d.mark_stored(&[b]);
        assert!(d.unstored(&[a, b, c]).iter().all(|(k, _)| *k == a));
    }
}
