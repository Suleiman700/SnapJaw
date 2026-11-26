//! Captures open in an editor or the preview ("docs"), kept in memory by id. The
//! editor gets the pixels over `snapjaw://localhost/doc/<id>/image`.

use crate::state::lock;
use image::RgbaImage;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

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
        }
    }
}

#[derive(Default)]
pub struct Docs {
    next: AtomicU64,
    map: Mutex<HashMap<u64, Doc>>,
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
        lock(&self.map).remove(&id)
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
}
