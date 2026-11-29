//! Moving history to another folder (spec §3, owner decision 2026-11-26): copy
//! everything, verify the copy, and only then remove the old files.
//!
//! "Verified" means: the copied database opens and lists exactly the same
//! `(id, image_path, thumb_path)` rows (and part rows) as the original, and every
//! copied image, thumbnail and part is byte-for-byte identical to its original.

use super::{HistoryStore, create_owned_dir, remove_quietly, stored_path};
use crate::error::{Error, Result};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const DB_FILE: &str = "history.db";
/// SQLite side files that may sit next to the database.
const DB_SIDE_FILES: [&str; 3] = ["history.db-journal", "history.db-wal", "history.db-shm"];

/// One capture's files, relative to the history root.
type Row = (i64, PathBuf, PathBuf);
/// One part file: capture id, part number, path relative to the history root.
type PartRow = (i64, u32, PathBuf);

/// A verified copy of a history. Until [`Relocation::remove_old`] runs, the old
/// history is untouched and complete.
pub struct Relocation {
    old_root: PathBuf,
    new_root: PathBuf,
    /// Copied files relative to either root: the database, then images/thumbnails.
    files: Vec<PathBuf>,
    /// Month folders this copy created under the new root.
    created_dirs: Vec<PathBuf>,
    pub captures: u64,
    pub bytes: u64,
}

/// Never prints paths (they are private).
impl std::fmt::Debug for Relocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Relocation")
            .field("captures", &self.captures)
            .field("bytes", &self.bytes)
            .finish_non_exhaustive()
    }
}

impl HistoryStore {
    /// Copy this history into `to_root` and verify the copy (see module docs).
    ///
    /// Fails with [`Error::Relocate`] if `to_root` already holds a history or
    /// overlaps the current root. On any failure everything copied so far is
    /// removed again; the current history is never modified.
    pub fn copy_to(&self, to_root: &Path) -> Result<Relocation> {
        if to_root.join(DB_FILE).exists() {
            return Err(Error::Relocate(
                "the folder already contains a SnapJaw history",
            ));
        }
        if overlaps(&self.root, to_root)? {
            return Err(Error::Relocate("the new folder overlaps the current one"));
        }
        let rows = self.stored_rows()?;
        let parts = self.stored_parts()?;
        if let Some(parent) = to_root.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        create_owned_dir(to_root)?;
        let mut copy = Relocation {
            old_root: self.root.clone(),
            new_root: to_root.to_path_buf(),
            files: Vec::new(),
            created_dirs: Vec::new(),
            captures: rows.len() as u64,
            bytes: 0,
        };
        match self.copy_into(&mut copy, &rows, &parts) {
            Ok(()) => Ok(copy),
            Err(e) => {
                copy.remove_copy();
                Err(e)
            }
        }
    }

    /// Every row's id and relative file paths, rejecting tampered paths.
    fn stored_rows(&self) -> Result<Vec<Row>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, image_path, thumb_path FROM captures ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, image, thumb) = row?;
            // Same rule as reading: only plain relative paths inside the root.
            stored_path(&self.root, &image, 1)
                .and_then(|_| stored_path(&self.root, &thumb, 2))
                .map_err(|_| Error::Relocate("the history has damaged entries"))?;
            out.push((id, PathBuf::from(image), PathBuf::from(thumb)));
        }
        Ok(out)
    }

    fn copy_into(&self, copy: &mut Relocation, rows: &[Row], parts: &[PartRow]) -> Result<()> {
        let db = copy.new_root.join(DB_FILE);
        let db_text = db
            .to_str()
            .ok_or(Error::Relocate("the folder name is not valid Unicode"))?
            .to_string();
        copy.files.push(PathBuf::from(DB_FILE));
        // A consistent snapshot of the index, taken through the open connection.
        self.conn.execute("VACUUM INTO ?1", [db_text])?;
        let part_files = parts.iter().map(|(_, _, rel)| rel);
        let files = rows
            .iter()
            .flat_map(|(_, image, thumb)| [image, thumb])
            .chain(part_files);
        for rel in files {
            if let Some(dir) = rel.parent().filter(|d| !d.as_os_str().is_empty()) {
                let target = copy.new_root.join(dir);
                if !target.is_dir() {
                    create_owned_dir(&target)?;
                    copy.created_dirs.push(dir.to_path_buf());
                }
            }
            copy.bytes += copy_new(&self.root.join(rel), &copy.new_root.join(rel))?;
            copy.files.push(rel.clone());
        }
        let copied = HistoryStore::open(&copy.new_root)?;
        if copied.stored_rows()?.as_slice() != rows || copied.stored_parts()?.as_slice() != parts {
            return Err(Error::Relocate("the copied index does not match"));
        }
        drop(copied);
        for rel in copy.files.iter().filter(|f| f.as_os_str() != DB_FILE) {
            if !same_contents(&self.root.join(rel), &copy.new_root.join(rel))? {
                return Err(Error::Relocate("a copied file does not match"));
            }
        }
        Ok(())
    }
}

impl Relocation {
    pub fn new_root(&self) -> &Path {
        &self.new_root
    }

    /// Remove the old history after switching to the copy. Call only once the old
    /// `HistoryStore` is dropped (Windows cannot delete an open database). Removes
    /// only what SnapJaw wrote: the listed images and thumbnails, the database and
    /// its side files, then month folders and (with `remove_root_dir`) the root,
    /// each only if empty. Returns how many files could not be removed.
    pub fn remove_old(&self, remove_root_dir: bool) -> usize {
        let mut left = 0;
        for rel in &self.files {
            if !remove_file(&self.old_root.join(rel)) {
                left += 1;
            }
        }
        for side in DB_SIDE_FILES {
            remove_file(&self.old_root.join(side));
        }
        for dir in self.month_dirs() {
            let _ = fs::remove_dir(self.old_root.join(dir));
        }
        if remove_root_dir {
            let _ = fs::remove_dir(&self.old_root);
        }
        left
    }

    /// Undo the copy (for example when the new location cannot be saved). The old
    /// history is not touched.
    pub fn remove_copy(&self) {
        for rel in &self.files {
            remove_quietly(&self.new_root.join(rel));
        }
        for side in DB_SIDE_FILES {
            remove_quietly(&self.new_root.join(side));
        }
        for dir in self.created_dirs.iter().rev() {
            let _ = fs::remove_dir(self.new_root.join(dir));
        }
    }

    fn month_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = self
            .files
            .iter()
            .filter_map(|f| f.parent())
            .filter(|d| !d.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        dirs.sort();
        dirs.dedup();
        dirs
    }
}

/// Copy `from` to the new file `to` (never overwriting) and flush it to disk.
fn copy_new(from: &Path, to: &Path) -> Result<u64> {
    let bytes = fs::read(from)?;
    let mut file = match OpenOptions::new().write(true).create_new(true).open(to) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            return Err(Error::Relocate(
                "a file with the same name already exists in the new folder",
            ));
        }
        Err(e) => return Err(e.into()),
    };
    if let Err(e) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
        drop(file);
        remove_quietly(to);
        return Err(e.into());
    }
    Ok(bytes.len() as u64)
}

fn same_contents(a: &Path, b: &Path) -> Result<bool> {
    if fs::metadata(a)?.len() != fs::metadata(b)?.len() {
        return Ok(false);
    }
    Ok(fs::read(a)? == fs::read(b)?)
}

/// `true` when the file is gone (removed now or already missing).
fn remove_file(path: &Path) -> bool {
    match fs::remove_file(path) {
        Ok(()) => true,
        Err(e) if e.kind() == ErrorKind::NotFound => true,
        Err(e) => {
            tracing::warn!(kind = ?e.kind(), "could not remove an old history file");
            false
        }
    }
}

/// `a` inside `b`, `b` inside `a`, or the same folder.
fn overlaps(a: &Path, b: &Path) -> Result<bool> {
    let (a, b) = (resolve(a)?, resolve(b)?);
    Ok(a.starts_with(&b) || b.starts_with(&a))
}

/// Canonical form of a path that may not exist yet: canonicalise the nearest
/// existing ancestor and append the rest.
fn resolve(path: &Path) -> Result<PathBuf> {
    let mut existing = path.to_path_buf();
    let mut rest = Vec::new();
    while !existing.exists() {
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                existing = parent.to_path_buf();
            }
            _ => break,
        }
    }
    let mut out = if existing.as_os_str().is_empty() {
        std::env::current_dir()?
    } else {
        existing.canonicalize()?
    };
    for name in rest.iter().rev() {
        out.push(name);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{ListFilter, NewCapture};
    use crate::mode::CaptureMode;

    const NOV_2026: i64 = 1_795_000_000_000;

    fn add(store: &mut HistoryStore, stem: &str, at: i64) -> i64 {
        store
            .insert(NewCapture {
                created_at: at,
                mode: CaptureMode::Region,
                width: 4,
                height: 2,
                image_png: stem.as_bytes(),
                thumb_png: b"thumb",
                file_stem: stem,
                app: None,
            })
            .unwrap()
            .id
    }

    #[test]
    fn copies_verifies_and_removes_the_old_history() {
        let dir = tempfile::tempdir().unwrap();
        let old_root = dir.path().join("old");
        let new_root = dir.path().join("picked").join("history");
        let mut store = HistoryStore::open(&old_root).unwrap();
        let a = add(&mut store, "alpha", NOV_2026);
        let b = add(&mut store, "beta", NOV_2026 + 1_000);
        store.set_notes(a, "remember this").unwrap();
        store.set_starred(b, true).unwrap();
        store.set_annotations(b, Some("{\"version\":1}")).unwrap();

        let reloc = store.copy_to(&new_root).unwrap();
        assert_eq!(reloc.captures, 2);
        assert_eq!(
            reloc.bytes,
            ("alpha".len() + "beta".len() + 2 * "thumb".len()) as u64
        );
        assert_eq!(reloc.new_root(), new_root.as_path());
        // The old history stays complete until `remove_old`.
        assert_eq!(store.list(&ListFilter::default()).unwrap().len(), 2);

        let copied = HistoryStore::open(&new_root).unwrap();
        let rec = copied.get(a).unwrap().unwrap();
        assert_eq!(rec.notes, "remember this");
        assert_eq!(fs::read(&rec.image_path).unwrap(), b"alpha");
        let starred = copied.get(b).unwrap().unwrap();
        assert!(starred.starred);
        assert_eq!(starred.annotations.as_deref(), Some("{\"version\":1}"));
        drop(copied);

        let old_image = store.get(a).unwrap().unwrap().image_path;
        drop(store);
        assert_eq!(reloc.remove_old(true), 0);
        assert!(!old_image.exists());
        assert!(!old_root.exists());
        assert!(new_root.join("history.db").exists());
    }

    #[test]
    fn refuses_a_folder_with_a_history_or_an_overlapping_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("h");
        let mut store = HistoryStore::open(&root).unwrap();
        add(&mut store, "one", NOV_2026);
        let other = dir.path().join("other");
        drop(HistoryStore::open(&other).unwrap());

        assert!(matches!(store.copy_to(&other), Err(Error::Relocate(_))));
        assert!(matches!(
            store.copy_to(&root.join("inner")),
            Err(Error::Relocate(_))
        ));
        assert!(!root.join("inner").exists());
        assert!(matches!(store.copy_to(dir.path()), Err(Error::Relocate(_))));
    }

    #[test]
    fn a_failed_copy_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = HistoryStore::open(&dir.path().join("h")).unwrap();
        let id = add(&mut store, "gone", NOV_2026);
        // An image missing on disk makes the copy fail part-way.
        fs::remove_file(store.get(id).unwrap().unwrap().image_path).unwrap();
        let target = dir.path().join("new");
        assert!(store.copy_to(&target).is_err());
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    }

    #[test]
    fn remove_copy_undoes_a_verified_copy() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = HistoryStore::open(&dir.path().join("h")).unwrap();
        add(&mut store, "kept", NOV_2026);
        let target = dir.path().join("new");
        let reloc = store.copy_to(&target).unwrap();
        reloc.remove_copy();
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
        assert_eq!(store.stats().unwrap().count, 1);
    }

    #[test]
    fn parts_move_with_their_capture() {
        let dir = tempfile::tempdir().unwrap();
        let old_root = dir.path().join("old");
        let new_root = dir.path().join("new");
        let mut store = HistoryStore::open(&old_root).unwrap();
        let a = add(&mut store, "alpha", NOV_2026);
        store.add_part(a, 1, b"extra").unwrap();
        let old_part = store.parts(a).unwrap()[0].path.clone();

        let reloc = store.copy_to(&new_root).unwrap();
        assert_eq!(
            reloc.bytes,
            ("alpha".len() + "thumb".len() + "extra".len()) as u64
        );
        let copied = HistoryStore::open(&new_root).unwrap();
        let parts = copied.parts(a).unwrap();
        assert_eq!(parts.len(), 1);
        assert!(parts[0].path.starts_with(&new_root));
        assert_eq!(fs::read(&parts[0].path).unwrap(), b"extra");
        drop(copied);

        drop(store);
        assert_eq!(reloc.remove_old(true), 0);
        assert!(!old_part.exists());
        assert!(!old_root.exists());
    }

    #[test]
    fn a_damaged_part_path_stops_the_move() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = HistoryStore::open(&dir.path().join("h")).unwrap();
        let a = add(&mut store, "alpha", NOV_2026);
        store.add_part(a, 1, b"extra").unwrap();
        store
            .conn
            .execute("UPDATE capture_parts SET path = '../x.png'", [])
            .unwrap();
        assert!(matches!(
            store.copy_to(&dir.path().join("new")),
            Err(Error::Relocate(_))
        ));
    }
}
