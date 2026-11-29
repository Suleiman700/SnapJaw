//! Extra images of a capture ("parts"): captures added to an edited capture in the
//! editor. Each part is a PNG next to the capture's image (`<stem>.part<N>.png`,
//! numbered `(2)`, `(3)` on collision) with a row in `capture_parts`; the editor's
//! annotation document refers to parts by their number only, never by path.
//!
//! A part's bytes count towards its capture's `size_bytes`, so purging by size
//! and the history size include them. Deleting a capture (also by purge or
//! "Clear all") removes its parts. Stored paths are validated like the capture's
//! own: only plain relative paths inside the history root.

use super::{HistoryStore, create_new, remove_quietly, stored_path, to_db_path};
use crate::error::{Error, Result};
use rusqlite::{OptionalExtension, params};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Highest `(N)` suffix tried for a part file name before giving up.
const MAX_PART_NAME_ATTEMPTS: u32 = 1_000;

#[derive(Clone, PartialEq, Eq)]
pub struct PartRecord {
    /// The number the annotation document uses for this part (1 or more).
    pub part: u32,
    pub path: PathBuf,
    pub size_bytes: u64,
}

/// Never prints the path (it is private).
impl std::fmt::Debug for PartRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PartRecord")
            .field("part", &self.part)
            .field("size_bytes", &self.size_bytes)
            .finish_non_exhaustive()
    }
}

impl HistoryStore {
    /// Capture `id`'s parts, by number. A row with a damaged path is logged by
    /// id, skipped and never touched.
    pub fn parts(&self, id: i64) -> Result<Vec<PartRecord>> {
        let mut out = Vec::new();
        for (part, raw, size) in self.part_rows(id)? {
            match stored_path(&self.root, &raw, 2) {
                Ok(path) => out.push(PartRecord {
                    part,
                    path,
                    size_bytes: size,
                }),
                Err(_) => tracing::warn!(id, part, "skipping a history part with a damaged path"),
            }
        }
        Ok(out)
    }

    /// The highest part number capture `id` has stored (0: none), damaged rows
    /// included, so a new part never reuses a number.
    pub fn max_part(&self, id: i64) -> Result<u32> {
        let max: Option<i64> = self.conn.query_row(
            "SELECT MAX(part) FROM capture_parts WHERE capture_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        Ok(u32::try_from(max.unwrap_or(0)).unwrap_or(0))
    }

    /// Store `png` as part `part` of capture `id`, next to the capture's image.
    /// A part number that is already stored is left as it is.
    pub fn add_part(&self, id: i64, part: u32, png: &[u8]) -> Result<()> {
        if part == 0 {
            return Err(Error::Io(std::io::Error::new(
                ErrorKind::InvalidInput,
                "part numbers start at 1",
            )));
        }
        let image_rel = self.image_rel(id)?;
        let exists: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM capture_parts WHERE capture_id = ?1 AND part = ?2",
                params![id, part],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_some() {
            return Ok(());
        }
        let stem = image_rel
            .file_stem()
            .and_then(|s| s.to_str())
            .map_or_else(|| id.to_string(), str::to_string);
        let dir = image_rel
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let rel = self.create_part_file(&dir, &format!("{stem}.part{part}"), png)?;
        let abs = self.root.join(&rel);
        let linked = (|| -> Result<()> {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute(
                "INSERT INTO capture_parts (capture_id, part, path, size_bytes) VALUES (?1, ?2, ?3, ?4)",
                params![id, part, to_db_path(&rel), png.len() as i64],
            )?;
            tx.execute(
                "UPDATE captures SET size_bytes = size_bytes + ?1 WHERE id = ?2",
                params![png.len() as i64, id],
            )?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(e) = linked {
            remove_quietly(&abs);
            return Err(e);
        }
        Ok(())
    }

    /// Remove every part of capture `id` whose number is not in `keep` (rows and
    /// files). Damaged rows are removed from the index but their files are not
    /// touched.
    pub fn retain_parts(&self, id: i64, keep: &[u32]) -> Result<()> {
        let gone: Vec<(u32, String, u64)> = self
            .part_rows(id)?
            .into_iter()
            .filter(|(part, _, _)| !keep.contains(part))
            .collect();
        if gone.is_empty() {
            return Ok(());
        }
        let freed: u64 = gone.iter().map(|(_, _, size)| size).sum();
        let tx = self.conn.unchecked_transaction()?;
        for (part, _, _) in &gone {
            tx.execute(
                "DELETE FROM capture_parts WHERE capture_id = ?1 AND part = ?2",
                params![id, part],
            )?;
        }
        tx.execute(
            "UPDATE captures SET size_bytes = MAX(0, size_bytes - ?1) WHERE id = ?2",
            params![freed as i64, id],
        )?;
        tx.commit()?;
        for (_, raw, _) in gone {
            if let Ok(path) = stored_path(&self.root, &raw, 2) {
                remove_quietly(&path);
            }
        }
        Ok(())
    }

    /// Every part row of capture `id`: number, stored path, size.
    fn part_rows(&self, id: i64) -> Result<Vec<(u32, String, u64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT part, path, size_bytes FROM capture_parts WHERE capture_id = ?1 ORDER BY part",
        )?;
        let rows = stmt
            .query_map([id], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, String>(1)?,
                    u64::try_from(r.get::<_, i64>(2)?).unwrap_or(0),
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// The capture's image path relative to the root (validated).
    fn image_rel(&self, id: i64) -> Result<PathBuf> {
        let raw: String = self
            .conn
            .query_row("SELECT image_path FROM captures WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or(Error::NotFound(id))?;
        stored_path(&self.root, &raw, 0)?;
        Ok(PathBuf::from(raw))
    }

    /// Create and fill the first free `<name>[ (N)].png` in `dir` (relative).
    fn create_part_file(&self, dir: &Path, name: &str, png: &[u8]) -> Result<PathBuf> {
        for i in 1..=MAX_PART_NAME_ATTEMPTS {
            let file = if i == 1 {
                format!("{name}.png")
            } else {
                format!("{name} ({i}).png")
            };
            let rel = dir.join(file);
            let abs = self.root.join(&rel);
            let Some(mut f) = create_new(&abs)? else {
                continue;
            };
            if let Err(e) = f.write_all(png) {
                drop(f);
                remove_quietly(&abs);
                return Err(e.into());
            }
            return Ok(rel);
        }
        Err(Error::Io(std::io::Error::new(
            ErrorKind::AlreadyExists,
            "no free file name",
        )))
    }

    /// Part files of capture `id` that `delete` removes (damaged rows skipped).
    pub(super) fn part_paths(&self, id: i64) -> Result<Vec<PathBuf>> {
        Ok(self.parts(id)?.into_iter().map(|p| p.path).collect())
    }

    /// Every part row, for moving the history: capture id, number, relative path.
    /// Fails on a damaged path, like the capture rows do.
    pub(super) fn stored_parts(&self) -> Result<Vec<(i64, u32, PathBuf)>> {
        let mut stmt = self.conn.prepare(
            "SELECT capture_id, part, path FROM capture_parts ORDER BY capture_id, part",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, u32>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut out = Vec::with_capacity(rows.len());
        for (id, part, raw) in rows {
            stored_path(&self.root, &raw, 2)
                .map_err(|_| Error::Relocate("the history has damaged entries"))?;
            out.push((id, part, PathBuf::from(raw)));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::{T, add, store};
    use crate::history::{ListFilter, PurgePolicy};
    use crate::mode::CaptureMode;

    #[test]
    fn a_part_is_stored_next_to_the_image_and_counted() {
        let (_d, mut s) = store();
        let r = add(&mut s, T, CaptureMode::Region);
        s.add_part(r.id, 1, b"part-one").unwrap();
        s.add_part(r.id, 2, b"p2").unwrap();
        let parts = s.parts(r.id).unwrap();
        assert_eq!(parts.iter().map(|p| p.part).collect::<Vec<_>>(), [1, 2]);
        assert!(parts[0].path.ends_with("11-2026/shot.part1.png"));
        assert_eq!(parts[0].path.parent(), r.image_path.parent());
        assert_eq!(std::fs::read(&parts[0].path).unwrap(), b"part-one");
        assert_eq!(parts[1].size_bytes, 2);
        assert_eq!(s.get(r.id).unwrap().unwrap().size_bytes, 5 + 8 + 2);
        assert_eq!(s.max_part(r.id).unwrap(), 2);
        // Storing the same number again changes nothing.
        s.add_part(r.id, 1, b"other").unwrap();
        assert_eq!(std::fs::read(&parts[0].path).unwrap(), b"part-one");
        assert_eq!(s.get(r.id).unwrap().unwrap().size_bytes, 15);
    }

    #[test]
    fn part_names_never_overwrite_a_file() {
        let (_d, mut s) = store();
        let r = add(&mut s, T, CaptureMode::Region);
        let taken = r.image_path.with_file_name("shot.part1.png");
        std::fs::write(&taken, b"someone else's").unwrap();
        s.add_part(r.id, 1, b"mine").unwrap();
        assert_eq!(std::fs::read(&taken).unwrap(), b"someone else's");
        let parts = s.parts(r.id).unwrap();
        assert!(parts[0].path.ends_with("shot.part1 (2).png"));
    }

    #[test]
    fn parts_of_an_unknown_capture_are_refused() {
        let (_d, s) = store();
        assert!(matches!(s.add_part(99, 1, b"x"), Err(Error::NotFound(99))));
        assert!(s.parts(99).unwrap().is_empty());
        assert_eq!(s.max_part(99).unwrap(), 0);
    }

    #[test]
    fn retain_removes_unused_parts_and_their_bytes() {
        let (_d, mut s) = store();
        let r = add(&mut s, T, CaptureMode::Region);
        s.add_part(r.id, 1, b"aaa").unwrap();
        s.add_part(r.id, 2, b"bbbb").unwrap();
        let first = s.parts(r.id).unwrap()[0].path.clone();
        s.retain_parts(r.id, &[2]).unwrap();
        assert!(!first.exists());
        assert_eq!(
            s.parts(r.id)
                .unwrap()
                .iter()
                .map(|p| p.part)
                .collect::<Vec<_>>(),
            [2]
        );
        assert_eq!(s.get(r.id).unwrap().unwrap().size_bytes, 5 + 4);
        s.retain_parts(r.id, &[]).unwrap();
        assert!(s.parts(r.id).unwrap().is_empty());
        assert_eq!(s.get(r.id).unwrap().unwrap().size_bytes, 5);
    }

    #[test]
    fn deleting_a_capture_removes_its_parts() {
        let (_d, mut s) = store();
        let r = add(&mut s, T, CaptureMode::Region);
        s.add_part(r.id, 1, b"aaa").unwrap();
        let part = s.parts(r.id).unwrap()[0].path.clone();
        assert_eq!(s.delete(r.id).unwrap(), 8);
        assert!(!part.exists());
        assert!(s.parts(r.id).unwrap().is_empty());
    }

    #[test]
    fn purge_and_clear_remove_parts() {
        let (_d, mut s) = store();
        let old = add(
            &mut s,
            T - 40 * crate::history::tests::DAY,
            CaptureMode::Region,
        );
        let kept = add(&mut s, T, CaptureMode::Region);
        s.add_part(old.id, 1, b"old").unwrap();
        s.add_part(kept.id, 1, b"new").unwrap();
        let old_part = s.parts(old.id).unwrap()[0].path.clone();
        let kept_part = s.parts(kept.id).unwrap()[0].path.clone();
        let report = s
            .purge(
                &PurgePolicy {
                    max_age_days: Some(30),
                    max_size_bytes: None,
                },
                T,
            )
            .unwrap();
        assert_eq!(report.deleted, 1);
        assert_eq!(report.freed_bytes, 8);
        assert!(!old_part.exists());
        assert!(kept_part.exists());
        s.clear(true).unwrap();
        assert!(!kept_part.exists());
        assert!(s.list(&ListFilter::default()).unwrap().is_empty());
    }

    #[test]
    fn a_tampered_part_path_is_skipped_and_never_deleted() {
        let (_d, mut s) = store();
        let r = add(&mut s, T, CaptureMode::Region);
        s.add_part(r.id, 1, b"aaa").unwrap();
        let sentinel = s.root().parent().unwrap().join("outside.png");
        std::fs::write(&sentinel, b"keep").unwrap();
        for bad in ["../outside.png", "/etc/outside.png", ""] {
            s.conn
                .execute(
                    "UPDATE capture_parts SET path = ?1 WHERE capture_id = ?2",
                    params![bad, r.id],
                )
                .unwrap();
            assert!(s.parts(r.id).unwrap().is_empty(), "{bad}");
        }
        assert_eq!(s.max_part(r.id).unwrap(), 1);
        s.retain_parts(r.id, &[]).unwrap();
        s.add_part(r.id, 1, b"bbb").unwrap();
        s.conn
            .execute(
                "UPDATE capture_parts SET path = '../outside.png' WHERE capture_id = ?1",
                [r.id],
            )
            .unwrap();
        s.delete(r.id).unwrap();
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"keep");
    }

    #[test]
    fn part_debug_hides_the_path() {
        let p = PartRecord {
            part: 3,
            path: PathBuf::from("/private/secret_name.part3.png"),
            size_bytes: 9,
        };
        let text = format!("{p:?}");
        assert!(!text.contains("secret"), "{text}");
        assert!(text.contains('3'));
    }
}
