//! Local rotating log file: `snapjaw.log` plus `snapjaw.1.log` … `snapjaw.4.log`,
//! 1 MB each (spec §5).
//!
//! Log lines carry event names, counts, error kinds and timings only. Never log
//! pixels, OCR text, notes, app names, window titles, file names or paths.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tracing_subscriber::fmt::MakeWriter;

pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const KEEP_FILES: usize = 5;
const STEM: &str = "snapjaw";

/// Append-only log file that rotates to `<stem>.1.log` … when it would grow
/// past `max_bytes`, keeping `keep` files in total.
pub struct RotatingFile {
    dir: PathBuf,
    stem: String,
    max_bytes: u64,
    keep: usize,
    file: Option<File>,
    written: u64,
}

impl RotatingFile {
    pub fn open(dir: &Path, stem: &str, max_bytes: u64, keep: usize) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let path = dir.join(format!("{stem}.log"));
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let written = file.metadata()?.len();
        Ok(Self {
            dir: dir.to_path_buf(),
            stem: stem.to_string(),
            max_bytes,
            keep: keep.max(1),
            file: Some(file),
            written,
        })
    }

    /// `index` 0 is the live file.
    pub fn path(&self, index: usize) -> PathBuf {
        if index == 0 {
            self.dir.join(format!("{}.log", self.stem))
        } else {
            self.dir.join(format!("{}.{index}.log", self.stem))
        }
    }

    fn rotate(&mut self) -> io::Result<()> {
        // Close first: Windows cannot rename an open file.
        self.file = None;
        match fs::remove_file(self.path(self.keep - 1)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        for i in (0..self.keep - 1).rev() {
            let from = self.path(i);
            if from.exists() {
                fs::rename(&from, self.path(i + 1))?;
            }
        }
        self.file = Some(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.path(0))?,
        );
        self.written = 0;
        Ok(())
    }
}

impl Write for RotatingFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.file.is_none()
            || (self.written > 0 && self.written + buf.len() as u64 > self.max_bytes)
        {
            self.rotate()?;
        }
        let file = self.file.as_mut().expect("rotate always opens a file");
        let n = file.write(buf)?;
        self.written += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), Write::flush)
    }
}

/// Thread-safe handle used as the `tracing` writer.
#[derive(Clone)]
pub struct SharedLog(Arc<Mutex<RotatingFile>>);

impl SharedLog {
    pub fn new(file: RotatingFile) -> Self {
        Self(Arc::new(Mutex::new(file)))
    }
}

impl Write for SharedLog {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).flush()
    }
}

impl<'a> MakeWriter<'a> for SharedLog {
    type Writer = SharedLog;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Send `tracing` output at INFO and above to the rotating file in `dir`.
pub fn init(dir: &Path) -> io::Result<()> {
    let file = RotatingFile::open(dir, STEM, MAX_FILE_BYTES, KEEP_FILES)?;
    tracing_subscriber::fmt()
        .with_writer(SharedLog::new(file))
        .with_ansi(false)
        .with_target(false)
        .with_max_level(tracing::Level::INFO)
        .try_init()
        .map_err(|e| io::Error::other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: usize) -> Vec<u8> {
        format!("{n:029}\n").into_bytes() // 30 bytes
    }

    #[test]
    fn rotates_and_keeps_at_most_keep_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut log = RotatingFile::open(dir.path(), "t", 100, 3).unwrap();
        for n in 0..20 {
            log.write_all(&line(n)).unwrap();
        }
        log.flush().unwrap();
        for i in 0..3 {
            let len = fs::metadata(log.path(i)).unwrap().len();
            assert!(len <= 100, "file {i} has {len} bytes");
        }
        assert!(!log.path(3).exists());
        // Newest line is in the live file, older ones moved down.
        let live = fs::read_to_string(log.path(0)).unwrap();
        assert!(live.ends_with(&String::from_utf8(line(19)).unwrap()));
    }

    #[test]
    fn reopening_continues_counting_existing_bytes() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut log = RotatingFile::open(dir.path(), "t", 100, 2).unwrap();
            log.write_all(&line(1)).unwrap();
            log.write_all(&line(2)).unwrap();
        }
        let mut log = RotatingFile::open(dir.path(), "t", 100, 2).unwrap();
        log.write_all(&line(3)).unwrap(); // 90 bytes: still fits
        assert!(!log.path(1).exists());
        log.write_all(&line(4)).unwrap(); // 120 bytes: rotates
        assert!(log.path(1).exists());
        assert_eq!(fs::metadata(log.path(0)).unwrap().len(), 30);
    }

    #[test]
    fn single_oversized_line_is_still_written() {
        let dir = tempfile::tempdir().unwrap();
        let mut log = RotatingFile::open(dir.path(), "t", 10, 2).unwrap();
        log.write_all(&line(7)).unwrap();
        assert_eq!(fs::metadata(log.path(0)).unwrap().len(), 30);
    }
}
