//! Capture history: image files on disk + SQLite index with FTS5 search.
//!
//! Layout under the chosen root: `history.db` plus `MM-YYYY/<stem>.png` and
//! `MM-YYYY/<stem>.thumb.png` (month from `created_at` in local time, matching the
//! local-time stamps in file names; `<stem>` is the
//! caller's file name, numbered `(2)`, `(3)` on collision, or the id if unusable). The root is restricted
//! to the current user only when this module creates it; folders the user picked
//! and their permissions are never changed. Month folders created here are
//! restricted to the current user. Images added to a capture in the editor sit
//! next to it as `<stem>.part<N>.png` (see `parts.rs`).

mod parts;
mod purge;
mod relocate;
pub use parts::PartRecord;
pub use purge::{PurgePolicy, PurgeReport};
pub use relocate::Relocation;

use crate::error::{Error, Result};
use crate::mode::CaptureMode;
use chrono::{DateTime, Datelike, Local};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// Schema version stored in `PRAGMA user_version`.
const SCHEMA_VERSION: i32 = 1;
/// How long a write waits for another connection's lock before failing.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
/// Highest `(N)` suffix tried before giving up.
const MAX_NAME_ATTEMPTS: u32 = 10_000;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS captures (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at  INTEGER NOT NULL,
    mode        TEXT    NOT NULL,
    width       INTEGER NOT NULL,
    height      INTEGER NOT NULL,
    image_path  TEXT    NOT NULL,
    thumb_path  TEXT    NOT NULL,
    annotations TEXT,
    notes       TEXT    NOT NULL DEFAULT '',
    ocr_text    TEXT    NOT NULL DEFAULT '',
    starred     INTEGER NOT NULL DEFAULT 0,
    size_bytes  INTEGER NOT NULL,
    app         TEXT
);
CREATE INDEX IF NOT EXISTS captures_created ON captures(created_at);
CREATE VIRTUAL TABLE IF NOT EXISTS captures_fts
    USING fts5(ocr_text, notes, content='captures', content_rowid='id');
CREATE TRIGGER IF NOT EXISTS captures_ai AFTER INSERT ON captures BEGIN
    INSERT INTO captures_fts(rowid, ocr_text, notes) VALUES (new.id, new.ocr_text, new.notes);
END;
CREATE TRIGGER IF NOT EXISTS captures_ad AFTER DELETE ON captures BEGIN
    INSERT INTO captures_fts(captures_fts, rowid, ocr_text, notes) VALUES ('delete', old.id, old.ocr_text, old.notes);
END;
CREATE TRIGGER IF NOT EXISTS captures_au AFTER UPDATE OF ocr_text, notes ON captures BEGIN
    INSERT INTO captures_fts(captures_fts, rowid, ocr_text, notes) VALUES ('delete', old.id, old.ocr_text, old.notes);
    INSERT INTO captures_fts(rowid, ocr_text, notes) VALUES (new.id, new.ocr_text, new.notes);
END;
CREATE TABLE IF NOT EXISTS capture_parts (
    capture_id  INTEGER NOT NULL,
    part        INTEGER NOT NULL,
    path        TEXT    NOT NULL,
    size_bytes  INTEGER NOT NULL,
    PRIMARY KEY (capture_id, part)
);
CREATE TRIGGER IF NOT EXISTS captures_parts_ad AFTER DELETE ON captures BEGIN
    DELETE FROM capture_parts WHERE capture_id = old.id;
END;
";

const COLUMNS: &str = "c.id, c.created_at, c.mode, c.width, c.height, c.image_path, c.thumb_path, \
                       c.annotations, c.notes, c.ocr_text, c.starred, c.size_bytes, c.app";

#[derive(Clone, PartialEq, Eq)]
pub struct CaptureRecord {
    pub id: i64,
    /// Unix milliseconds.
    pub created_at: i64,
    pub mode: CaptureMode,
    pub width: u32,
    pub height: u32,
    pub image_path: PathBuf,
    pub thumb_path: PathBuf,
    /// Editor's vector document (JSON), for re-editing.
    pub annotations: Option<String>,
    pub notes: String,
    pub ocr_text: String,
    pub starred: bool,
    pub size_bytes: u64,
    /// Raw name of the captured app, for display.
    pub app: Option<String>,
}

/// Never prints paths, notes, OCR text, annotations or the app name: they are
/// private and must not reach logs.
impl std::fmt::Debug for CaptureRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CaptureRecord")
            .field("id", &self.id)
            .field("created_at", &self.created_at)
            .field("mode", &self.mode)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("starred", &self.starred)
            .field("size_bytes", &self.size_bytes)
            .finish_non_exhaustive()
    }
}

pub struct NewCapture<'a> {
    pub created_at: i64,
    pub mode: CaptureMode,
    pub width: u32,
    pub height: u32,
    pub image_png: &'a [u8],
    pub thumb_png: &'a [u8],
    /// Already-expanded file name without extension (same stem as the saved file).
    pub file_stem: &'a str,
    /// Raw name of the captured app, stored for display.
    pub app: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListFilter {
    /// Free text; every word must prefix-match OCR text or notes.
    pub query: Option<String>,
    pub mode: Option<CaptureMode>,
    pub starred_only: bool,
    /// Inclusive lower bound, unix ms.
    pub from_ms: Option<i64>,
    /// Exclusive upper bound, unix ms.
    pub to_ms: Option<i64>,
    pub limit: u32,
    pub offset: u32,
}

impl Default for ListFilter {
    fn default() -> Self {
        Self {
            query: None,
            mode: None,
            starred_only: false,
            from_ms: None,
            to_ms: None,
            limit: 200,
            offset: 0,
        }
    }
}

/// Number of captures and their total size on disk (image + thumbnail).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HistoryStats {
    pub count: u64,
    pub bytes: u64,
}

pub struct HistoryStore {
    conn: Connection,
    root: PathBuf,
}

impl HistoryStore {
    /// Open (or create) the history at `root`.
    ///
    /// If `root` does not exist it is created and restricted to the current user.
    /// A folder the user already picked keeps its permissions untouched.
    pub fn open(root: &Path) -> Result<Self> {
        // Ownership is decided by the creation call itself, never by `exists()`.
        if let Some(parent) = root.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        create_owned_dir(root)?;
        let db_path = root.join("history.db");
        let conn = Connection::open(&db_path)?;
        restrict_file_to_user(&db_path)?;
        conn.busy_timeout(BUSY_TIMEOUT)?;
        let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(Error::HistoryTooNew(version));
        }
        conn.execute_batch(SCHEMA)?;
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(Self {
            conn,
            root: root.to_path_buf(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn insert(&mut self, new: NewCapture<'_>) -> Result<CaptureRecord> {
        // Only a month folder created here is restricted to the user.
        let rel_dir = PathBuf::from(month_folder(new.created_at)?);
        let month_dir = self.root.join(&rel_dir);
        create_owned_dir(&month_dir)?;
        let size = (new.image_png.len() + new.thumb_png.len()) as i64;

        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO captures (created_at, mode, width, height, image_path, thumb_path, size_bytes, app)
             VALUES (?1, ?2, ?3, ?4, '', '', ?5, ?6)",
            params![new.created_at, new.mode.as_str(), new.width, new.height, size, new.app],
        )?;
        let id = tx.last_insert_rowid();
        let stem = if stem_is_safe(new.file_stem) {
            new.file_stem.to_string()
        } else {
            id.to_string()
        };
        // On error `tx` is dropped, which rolls the row back.
        let (image_rel, thumb_rel) =
            create_pair(&self.root, &rel_dir, &stem, new.image_png, new.thumb_png)?;
        let image_abs = self.root.join(&image_rel);
        let thumb_abs = self.root.join(&thumb_rel);
        if let Err(e) = link_paths(tx, id, &image_rel, &thumb_rel) {
            // The row was rolled back with `tx`; do not leave the files orphaned.
            remove_quietly(&image_abs);
            remove_quietly(&thumb_abs);
            return Err(e);
        }
        self.get(id)?.ok_or(Error::NotFound(id))
    }

    pub fn get(&self, id: i64) -> Result<Option<CaptureRecord>> {
        let sql = format!("SELECT {COLUMNS} FROM captures c WHERE c.id = ?1");
        Ok(self
            .conn
            .query_row(&sql, [id], |row| record_from_row(&self.root, row))
            .optional()?)
    }

    pub fn list(&self, filter: &ListFilter) -> Result<Vec<CaptureRecord>> {
        let mut sql = format!("SELECT {COLUMNS} FROM captures c");
        let mut clauses: Vec<&str> = Vec::new();
        let mut args: Vec<Value> = Vec::new();
        if let Some(q) = filter.query.as_deref().and_then(fts_query) {
            sql.push_str(" JOIN captures_fts ON captures_fts.rowid = c.id");
            clauses.push("captures_fts MATCH ?");
            args.push(Value::Text(q));
        }
        if let Some(mode) = filter.mode {
            clauses.push("c.mode = ?");
            args.push(Value::Text(mode.as_str().into()));
        }
        if filter.starred_only {
            clauses.push("c.starred = 1");
        }
        if let Some(from) = filter.from_ms {
            clauses.push("c.created_at >= ?");
            args.push(Value::Integer(from));
        }
        if let Some(to) = filter.to_ms {
            clauses.push("c.created_at < ?");
            args.push(Value::Integer(to));
        }
        if !clauses.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&clauses.join(" AND "));
        }
        sql.push_str(" ORDER BY c.created_at DESC, c.id DESC LIMIT ? OFFSET ?");
        args.push(Value::Integer(filter.limit.into()));
        args.push(Value::Integer(filter.offset.into()));

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(args), |row| {
            let id: i64 = row.get(0)?;
            Ok((id, record_from_row(&self.root, row)))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, record) = row?;
            match record {
                Ok(r) => out.push(r),
                // Never log row content; the id alone identifies the bad row.
                Err(e) => tracing::warn!(id, error = %e, "skipping unreadable history row"),
            }
        }
        Ok(out)
    }

    pub fn set_notes(&self, id: i64, notes: &str) -> Result<()> {
        self.update(
            id,
            "UPDATE captures SET notes = ?1 WHERE id = ?2",
            Value::Text(notes.into()),
        )
    }

    pub fn set_ocr_text(&self, id: i64, text: &str) -> Result<()> {
        self.update(
            id,
            "UPDATE captures SET ocr_text = ?1 WHERE id = ?2",
            Value::Text(text.into()),
        )
    }

    pub fn set_annotations(&self, id: i64, json: Option<&str>) -> Result<()> {
        let value = json.map_or(Value::Null, |j| Value::Text(j.into()));
        self.update(
            id,
            "UPDATE captures SET annotations = ?1 WHERE id = ?2",
            value,
        )
    }

    pub fn set_starred(&self, id: i64, starred: bool) -> Result<()> {
        self.update(
            id,
            "UPDATE captures SET starred = ?1 WHERE id = ?2",
            Value::Integer(starred.into()),
        )
    }

    /// Delete the row and its files (image, thumbnail, parts). Returns the bytes freed.
    pub fn delete(&self, id: i64) -> Result<u64> {
        let record = self.get(id)?.ok_or(Error::NotFound(id))?;
        let parts = self.part_paths(id)?;
        // The `captures_parts_ad` trigger removes the part rows.
        self.conn
            .execute("DELETE FROM captures WHERE id = ?1", [id])?;
        remove_quietly(&record.image_path);
        remove_quietly(&record.thumb_path);
        for part in &parts {
            remove_quietly(part);
        }
        Ok(record.size_bytes)
    }

    pub fn total_size(&self) -> Result<u64> {
        let total: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(size_bytes), 0) FROM captures",
            [],
            |r| r.get(0),
        )?;
        Ok(total as u64)
    }

    pub fn stats(&self) -> Result<HistoryStats> {
        let (count, bytes): (i64, i64) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(size_bytes), 0) FROM captures",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(HistoryStats {
            count: count.max(0) as u64,
            bytes: bytes.max(0) as u64,
        })
    }

    /// Delete every capture and its files; starred ones only with `include_starred`
    /// (spec §4: "Clear all" with an "also delete starred" checkbox).
    pub fn clear(&self, include_starred: bool) -> Result<PurgeReport> {
        self.clear_all(include_starred)
    }

    fn update(&self, id: i64, sql: &str, value: Value) -> Result<()> {
        match self.conn.execute(sql, params![value, id])? {
            0 => Err(Error::NotFound(id)),
            _ => Ok(()),
        }
    }
}

/// Creates `dir` (its parent must exist). Only a folder created here is restricted to the
/// user; one that already exists keeps its permissions.
fn create_owned_dir(dir: &Path) -> Result<()> {
    match create_user_only_dir(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// A stem must be a single plain file name component that every OS accepts.
fn stem_is_safe(stem: &str) -> bool {
    !stem.is_empty()
        && stem != "."
        && stem != ".."
        && stem.len() <= crate::filename::MAX_STEM_BYTES
        && !stem.contains(['/', '\\', ':'])
        && !stem.chars().any(char::is_control)
        && !crate::filename::is_windows_reserved(stem)
}

/// `MM-YYYY` folder name for a capture time, in local time like the file-name stamps.
fn month_folder(created_at_ms: i64) -> Result<String> {
    let when = DateTime::from_timestamp_millis(created_at_ms)
        .ok_or(Error::InvalidTimestamp(created_at_ms))?
        .with_timezone(&Local);
    Ok(format!("{:02}-{:04}", when.month(), when.year()))
}

/// Creates and fills the first free `<stem>[ (N)].png` / `.thumb.png` pair, using
/// `create_new` so an existing file is never overwritten. Returns relative paths.
fn create_pair(
    root: &Path,
    rel_dir: &Path,
    stem: &str,
    image: &[u8],
    thumb: &[u8],
) -> Result<(PathBuf, PathBuf)> {
    for i in 1..=MAX_NAME_ATTEMPTS {
        let name = if i == 1 {
            stem.to_string()
        } else {
            format!("{stem} ({i})")
        };
        let image_rel = rel_dir.join(format!("{name}.png"));
        let thumb_rel = rel_dir.join(format!("{name}.thumb.png"));
        let image_abs = root.join(&image_rel);
        let thumb_abs = root.join(&thumb_rel);
        let Some(mut image_file) = create_new(&image_abs)? else {
            continue;
        };
        let mut thumb_file = match create_new(&thumb_abs) {
            Ok(Some(f)) => f,
            Ok(None) => {
                drop(image_file);
                remove_quietly(&image_abs);
                continue;
            }
            Err(e) => {
                drop(image_file);
                remove_quietly(&image_abs);
                return Err(e);
            }
        };
        let written = image_file
            .write_all(image)
            .and_then(|()| thumb_file.write_all(thumb));
        if let Err(e) = written {
            drop((image_file, thumb_file));
            remove_quietly(&image_abs);
            remove_quietly(&thumb_abs);
            return Err(e.into());
        }
        return Ok((image_rel, thumb_rel));
    }
    Err(Error::Io(std::io::Error::new(
        ErrorKind::AlreadyExists,
        "no free file name",
    )))
}

/// `Ok(None)` when the file already exists.
fn create_new(path: &Path) -> Result<Option<File>> {
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(f) => Ok(Some(f)),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Writes the stored paths and commits. On any error the transaction is dropped (rolled back).
fn link_paths(
    tx: rusqlite::Transaction<'_>,
    id: i64,
    image_rel: &Path,
    thumb_rel: &Path,
) -> Result<()> {
    tx.execute(
        "UPDATE captures SET image_path = ?1, thumb_path = ?2 WHERE id = ?3",
        params![to_db_path(image_rel), to_db_path(thumb_rel), id],
    )?;
    tx.commit()?;
    Ok(())
}

fn conversion_error(column: usize, message: &'static str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        rusqlite::types::Type::Text,
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            message,
        )),
    )
}

/// A stored path must be a plain relative path (no `..`, root or prefix) so that
/// file operations cannot escape the history directory.
fn stored_path(root: &Path, raw: &str, column: usize) -> rusqlite::Result<PathBuf> {
    let rel = Path::new(raw);
    let plain = rel.components().next().is_some()
        && rel.components().all(|c| matches!(c, Component::Normal(_)));
    if plain {
        Ok(root.join(rel))
    } else {
        Err(conversion_error(column, "invalid stored path"))
    }
}

fn record_from_row(root: &Path, row: &rusqlite::Row<'_>) -> rusqlite::Result<CaptureRecord> {
    let mode: String = row.get(2)?;
    let mode =
        CaptureMode::parse(&mode).ok_or_else(|| conversion_error(2, "unknown capture mode"))?;
    let image: String = row.get(5)?;
    let thumb: String = row.get(6)?;
    Ok(CaptureRecord {
        id: row.get(0)?,
        created_at: row.get(1)?,
        mode,
        width: row.get(3)?,
        height: row.get(4)?,
        image_path: stored_path(root, &image, 5)?,
        thumb_path: stored_path(root, &thumb, 6)?,
        annotations: row.get(7)?,
        notes: row.get(8)?,
        ocr_text: row.get(9)?,
        starred: row.get::<_, i64>(10)? != 0,
        size_bytes: u64::try_from(row.get::<_, i64>(11)?)
            .map_err(|_| conversion_error(11, "negative size"))?,
        app: row.get(12)?,
    })
}

/// Free text → safe FTS5 query: each word is quoted and prefix-matched; all must match.
fn fts_query(input: &str) -> Option<String> {
    let terms: Vec<String> = input
        .split_whitespace()
        .map(|w| format!("\"{}\"*", w.replace('"', "\"\"")))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

fn to_db_path(rel: &Path) -> String {
    rel.to_string_lossy().replace('\\', "/")
}

fn remove_quietly(path: &Path) {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!(error = %e, "could not remove history file");
        }
        _ => {}
    }
}

/// Creates the directory with mode 0o700 from the start (no world-readable window).
#[cfg(unix)]
fn create_user_only_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(dir)
}

#[cfg(not(unix))]
fn create_user_only_dir(dir: &Path) -> std::io::Result<()> {
    // Windows: the per-user AppData directory's ACL already limits access.
    fs::create_dir(dir)
}

/// `history.db` is created by SnapJaw, so it is always user-only (the folder is not touched).
#[cfg(unix)]
fn restrict_file_to_user(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

#[cfg(not(unix))]
fn restrict_file_to_user(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// 2026-11-26 12:00:00 UTC.
    pub(crate) const T: i64 = 1_795_694_400_000;
    pub(crate) const DAY: i64 = 86_400_000;

    pub(crate) fn store() -> (tempfile::TempDir, HistoryStore) {
        let dir = tempfile::tempdir().unwrap();
        let s = HistoryStore::open(&dir.path().join("history")).unwrap();
        (dir, s)
    }

    /// Inserts a capture whose files total 5 bytes.
    pub(crate) fn add(s: &mut HistoryStore, at: i64, mode: CaptureMode) -> CaptureRecord {
        s.insert(NewCapture {
            created_at: at,
            mode,
            width: 4,
            height: 3,
            image_png: b"img",
            thumb_png: b"th",
            file_stem: "shot",
            app: Some("Test App"),
        })
        .unwrap()
    }

    #[test]
    fn insert_writes_files_and_record() {
        let (_d, mut s) = store();
        let r = add(&mut s, T, CaptureMode::Region);
        assert!(r.image_path.ends_with("11-2026/shot.png"));
        assert!(r.thumb_path.ends_with("11-2026/shot.thumb.png"));
        assert_eq!(r.app.as_deref(), Some("Test App"));
        assert_eq!(std::fs::read(&r.image_path).unwrap(), b"img");
        assert_eq!(r.size_bytes, 5);
        assert_eq!((r.width, r.height, r.mode), (4, 3, CaptureMode::Region));
        assert_eq!(s.get(r.id).unwrap(), Some(r));
    }

    fn insert_stem(s: &mut HistoryStore, stem: &str) -> CaptureRecord {
        s.insert(NewCapture {
            created_at: T,
            mode: CaptureMode::Region,
            width: 4,
            height: 3,
            image_png: b"img",
            thumb_png: b"th",
            file_stem: stem,
            app: None,
        })
        .unwrap()
    }

    #[test]
    fn month_folder_uses_local_time() {
        // 2026-11-30 23:30 UTC: November in UTC, December east of UTC+0:30.
        let at = T + 4 * DAY + 11 * 3_600_000 + 30 * 60_000;
        let local = DateTime::from_timestamp_millis(at)
            .unwrap()
            .with_timezone(&Local)
            .format("%m-%Y")
            .to_string();
        assert_eq!(month_folder(at).unwrap(), local);
        assert!(matches!(
            month_folder(i64::MAX),
            Err(Error::InvalidTimestamp(_))
        ));
    }

    #[test]
    fn newer_schema_is_refused_and_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("history");
        drop(HistoryStore::open(&root).unwrap());
        let conn = rusqlite::Connection::open(root.join("history.db")).unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
        drop(conn);
        assert!(matches!(
            HistoryStore::open(&root),
            Err(Error::HistoryTooNew(99))
        ));
        let conn = rusqlite::Connection::open(root.join("history.db")).unwrap();
        let v: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 99);
    }

    #[test]
    fn fresh_database_gets_schema_version() {
        let (_d, s) = store();
        let conn = rusqlite::Connection::open(s.root().join("history.db")).unwrap();
        let v: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
    }

    #[test]
    fn record_debug_hides_private_fields() {
        let (_d, mut s) = store();
        let mut r = add(&mut s, T, CaptureMode::Region);
        r.notes = "my password".into();
        let text = format!("{r:?}");
        assert!(
            !text.contains("password") && !text.contains("Test App"),
            "{text}"
        );
        assert!(!text.contains("shot"), "{text}");
    }

    #[test]
    fn same_stem_gets_numbered_suffix_on_both_files() {
        let (_d, mut s) = store();
        let a = insert_stem(&mut s, "shot");
        let b = insert_stem(&mut s, "shot");
        assert!(a.image_path.ends_with("11-2026/shot.png"));
        assert!(a.thumb_path.ends_with("11-2026/shot.thumb.png"));
        assert!(b.image_path.ends_with("11-2026/shot (2).png"));
        assert!(b.thumb_path.ends_with("11-2026/shot (2).thumb.png"));
        assert_eq!(b.app, None);
    }

    #[test]
    fn existing_thumb_name_also_forces_suffix() {
        let (_d, mut s) = store();
        let month = s.root().join("11-2026");
        std::fs::create_dir(&month).unwrap();
        std::fs::write(month.join("shot.thumb.png"), b"x").unwrap();
        let r = insert_stem(&mut s, "shot");
        assert!(r.image_path.ends_with("11-2026/shot (2).png"));
        assert!(r.thumb_path.ends_with("11-2026/shot (2).thumb.png"));
    }

    #[test]
    fn unsafe_stems_fall_back_to_id() {
        let (_d, mut s) = store();
        let long = "x".repeat(201);
        for stem in [
            "../evil",
            "a\\b",
            "",
            ".",
            "..",
            "a:b",
            "a\u{7}b",
            "nul",
            "Com1.x",
            long.as_str(),
        ] {
            let r = insert_stem(&mut s, stem);
            assert!(r.image_path.ends_with(format!("11-2026/{}.png", r.id)));
            assert!(
                r.thumb_path
                    .ends_with(format!("11-2026/{}.thumb.png", r.id))
            );
        }
        assert!(!s.root().join("evil.png").exists());
    }

    #[cfg(unix)]
    #[test]
    fn existing_month_folder_permissions_are_untouched() {
        use std::os::unix::fs::PermissionsExt;
        let (_d, mut s) = store();
        let month = s.root().join("11-2026");
        std::fs::create_dir(&month).unwrap();
        std::fs::set_permissions(&month, std::fs::Permissions::from_mode(0o755)).unwrap();
        add(&mut s, T, CaptureMode::Region);
        let mode = std::fs::metadata(&month).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    #[cfg(unix)]
    #[test]
    fn root_is_user_only() {
        use std::os::unix::fs::PermissionsExt;
        let (_d, s) = store();
        let mode = std::fs::metadata(s.root()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn negative_size_row_is_rejected() {
        let (_d, mut s) = store();
        let r = add(&mut s, T, CaptureMode::Region);
        s.conn
            .execute("UPDATE captures SET size_bytes = -1 WHERE id = ?1", [r.id])
            .unwrap();
        assert!(s.get(r.id).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn history_db_is_user_only_and_picked_root_untouched() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("picked");
        std::fs::create_dir(&root).unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _s = HistoryStore::open(&root).unwrap();
        let mode_of = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode_of(&root.join("history.db")), 0o600);
        assert_eq!(mode_of(&root), 0o755);
    }

    #[cfg(unix)]
    #[test]
    fn existing_root_permissions_are_untouched() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("picked");
        std::fs::create_dir(&root).unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut s = HistoryStore::open(&root).unwrap();
        let r = add(&mut s, T, CaptureMode::Region);
        let mode_of = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode_of(&root), 0o755);
        assert_eq!(mode_of(&s.root().join("11-2026")), 0o700);
        assert!(r.image_path.starts_with(&root));
    }

    #[test]
    fn list_orders_newest_first_and_filters() {
        let (_d, mut s) = store();
        let a = add(&mut s, T - 2 * DAY, CaptureMode::Region);
        let b = add(&mut s, T - DAY, CaptureMode::Window);
        let c = add(&mut s, T, CaptureMode::Region);
        let ids = |f: &ListFilter| s.list(f).unwrap().iter().map(|r| r.id).collect::<Vec<_>>();
        assert_eq!(ids(&ListFilter::default()), vec![c.id, b.id, a.id]);
        assert_eq!(
            ids(&ListFilter {
                mode: Some(CaptureMode::Region),
                ..Default::default()
            }),
            vec![c.id, a.id]
        );
        s.set_starred(b.id, true).unwrap();
        assert_eq!(
            ids(&ListFilter {
                starred_only: true,
                ..Default::default()
            }),
            vec![b.id]
        );
        assert_eq!(
            ids(&ListFilter {
                from_ms: Some(T - DAY),
                to_ms: Some(T),
                ..Default::default()
            }),
            vec![b.id]
        );
        assert_eq!(
            ids(&ListFilter {
                limit: 1,
                offset: 1,
                ..Default::default()
            }),
            vec![b.id]
        );
    }

    #[test]
    fn search_matches_ocr_and_notes_by_prefix() {
        let (_d, mut s) = store();
        let a = add(&mut s, T, CaptureMode::Region);
        let b = add(&mut s, T + 1, CaptureMode::Region);
        s.set_ocr_text(a.id, "Invoice 4471 total due").unwrap();
        s.set_notes(b.id, "Bug report for checkout page").unwrap();
        let find = |q: &str| {
            s.list(&ListFilter {
                query: Some(q.into()),
                ..Default::default()
            })
            .unwrap()
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>()
        };
        assert_eq!(find("invoice"), vec![a.id]);
        assert_eq!(find("invo 44"), vec![a.id]);
        assert_eq!(find("checkout"), vec![b.id]);
        assert!(find("missing").is_empty());
        assert_eq!(find("   ").len(), 2);
        assert!(find(r#"he said "hi" OR"#).is_empty());
        s.set_ocr_text(a.id, "something else").unwrap();
        assert!(find("invoice").is_empty());
    }

    #[test]
    fn updates_on_unknown_id_fail() {
        let (_d, s) = store();
        assert!(matches!(s.set_notes(99, "x"), Err(Error::NotFound(99))));
        assert!(matches!(s.set_starred(99, true), Err(Error::NotFound(99))));
        assert!(matches!(s.delete(99), Err(Error::NotFound(99))));
    }

    #[test]
    fn annotations_round_trip() {
        let (_d, mut s) = store();
        let r = add(&mut s, T, CaptureMode::Region);
        s.set_annotations(r.id, Some(r#"{"shapes":[]}"#)).unwrap();
        assert_eq!(
            s.get(r.id).unwrap().unwrap().annotations.as_deref(),
            Some(r#"{"shapes":[]}"#)
        );
        s.set_annotations(r.id, None).unwrap();
        assert_eq!(s.get(r.id).unwrap().unwrap().annotations, None);
    }

    #[test]
    fn delete_removes_row_and_files_and_updates_total() {
        let (_d, mut s) = store();
        let a = add(&mut s, T, CaptureMode::Region);
        add(&mut s, T + 1, CaptureMode::Region);
        assert_eq!(s.total_size().unwrap(), 10);
        assert_eq!(s.delete(a.id).unwrap(), 5);
        assert!(s.get(a.id).unwrap().is_none());
        assert!(!a.image_path.exists() && !a.thumb_path.exists());
        assert_eq!(s.total_size().unwrap(), 5);
    }

    #[test]
    fn reopen_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("history");
        let id = {
            let mut s = HistoryStore::open(&root).unwrap();
            add(&mut s, T, CaptureMode::Multi).id
        };
        let s = HistoryStore::open(&root).unwrap();
        assert_eq!(s.get(id).unwrap().unwrap().mode, CaptureMode::Multi);
    }

    fn fts_hits(s: &HistoryStore, term: &str) -> i64 {
        s.conn
            .query_row(
                "SELECT count(*) FROM captures_fts WHERE captures_fts MATCH ?1",
                [term],
                |r| r.get(0),
            )
            .unwrap()
    }

    #[test]
    fn delete_removes_fts_entries() {
        let (_d, mut s) = store();
        let a = add(&mut s, T, CaptureMode::Region);
        s.set_ocr_text(a.id, "zebra invoice").unwrap();
        assert_eq!(fts_hits(&s, "zebra"), 1);
        s.delete(a.id).unwrap();
        assert_eq!(fts_hits(&s, "zebra"), 0);
        let found = s
            .list(&ListFilter {
                query: Some("zebra".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(found.is_empty());
    }

    #[test]
    fn replaced_notes_leave_no_stale_fts_entries() {
        let (_d, mut s) = store();
        let a = add(&mut s, T, CaptureMode::Region);
        s.set_notes(a.id, "alpha").unwrap();
        s.set_notes(a.id, "beta").unwrap();
        assert_eq!(fts_hits(&s, "alpha"), 0);
        let find = |q: &str| {
            s.list(&ListFilter {
                query: Some(q.into()),
                ..Default::default()
            })
            .unwrap()
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>()
        };
        assert!(find("alpha").is_empty());
        assert_eq!(find("beta"), vec![a.id]);
    }

    #[test]
    fn unknown_stored_mode_is_an_error_and_skipped_by_list() {
        let (_d, mut s) = store();
        let good = add(&mut s, T, CaptureMode::Region);
        let bad = add(&mut s, T + 1, CaptureMode::Window);
        s.conn
            .execute("UPDATE captures SET mode = 'bogus' WHERE id = ?1", [bad.id])
            .unwrap();
        assert!(matches!(s.get(bad.id), Err(Error::Db(_))));
        let listed: Vec<i64> = s
            .list(&ListFilter::default())
            .unwrap()
            .iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(listed, vec![good.id]);
    }

    #[test]
    fn tampered_path_is_rejected_and_never_deleted() {
        let (_d, mut s) = store();
        let a = add(&mut s, T, CaptureMode::Region);
        let sentinel = s.root().parent().unwrap().join("outside.png");
        std::fs::write(&sentinel, b"keep").unwrap();
        s.conn
            .execute(
                "UPDATE captures SET image_path = '../outside.png' WHERE id = ?1",
                [a.id],
            )
            .unwrap();
        assert!(matches!(s.get(a.id), Err(Error::Db(_))));
        assert!(s.delete(a.id).is_err());
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"keep");
    }

    #[test]
    fn failed_path_link_removes_written_files() {
        let (_d, mut s) = store();
        s.conn
            .execute_batch(
                "CREATE TRIGGER fail_link BEFORE UPDATE ON captures BEGIN SELECT RAISE(ABORT, 'boom'); END;",
            )
            .unwrap();
        let res = s.insert(NewCapture {
            created_at: T,
            mode: CaptureMode::Region,
            width: 4,
            height: 3,
            image_png: b"img",
            thumb_png: b"th",
            file_stem: "shot",
            app: None,
        });
        assert!(res.is_err());
        assert_eq!(
            std::fs::read_dir(s.root().join("11-2026")).unwrap().count(),
            0
        );
        s.conn.execute_batch("DROP TRIGGER fail_link").unwrap();
        assert!(s.list(&ListFilter::default()).unwrap().is_empty());
    }
}

#[cfg(test)]
mod stats_tests {
    use super::*;

    const NOV_2026: i64 = 1_795_000_000_000;

    fn add(store: &mut HistoryStore, stem: &str) -> i64 {
        store
            .insert(NewCapture {
                created_at: NOV_2026,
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
    fn stats_count_rows_and_sum_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = HistoryStore::open(dir.path()).unwrap();
        assert_eq!(store.stats().unwrap(), HistoryStats { count: 0, bytes: 0 });
        add(&mut store, "one");
        add(&mut store, "three");
        assert_eq!(
            store.stats().unwrap(),
            HistoryStats {
                count: 2,
                bytes: ("one".len() + "three".len() + 2 * "thumb".len()) as u64,
            }
        );
    }

    #[test]
    fn clear_keeps_starred_unless_asked() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = HistoryStore::open(dir.path()).unwrap();
        let a = add(&mut store, "a");
        let b = add(&mut store, "b");
        let c = add(&mut store, "c");
        store.set_starred(b, true).unwrap();
        let a_image = store.get(a).unwrap().unwrap().image_path;

        let report = store.clear(false).unwrap();
        assert_eq!(report.deleted, 2);
        assert_eq!(report.freed_bytes, 2 * (1 + "thumb".len()) as u64);
        assert!(!a_image.exists());
        assert!(store.get(c).unwrap().is_none());
        assert!(store.get(b).unwrap().unwrap().starred);

        assert_eq!(store.clear(true).unwrap().deleted, 1);
        assert_eq!(store.stats().unwrap().count, 0);
    }
}
