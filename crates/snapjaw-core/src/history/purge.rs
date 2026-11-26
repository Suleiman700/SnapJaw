use super::HistoryStore;
use crate::error::{Error, Result};
use crate::settings::HistorySettings;

const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PurgePolicy {
    pub max_age_days: Option<u32>,
    pub max_size_bytes: Option<u64>,
}

impl From<&HistorySettings> for PurgePolicy {
    fn from(h: &HistorySettings) -> Self {
        Self {
            max_age_days: h.max_age_days,
            max_size_bytes: h.max_size_mb.map(|mb| mb.saturating_mul(1024 * 1024)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PurgeReport {
    pub deleted: usize,
    pub freed_bytes: u64,
}

impl PurgeReport {
    fn add(&mut self, freed: u64) {
        self.deleted += 1;
        self.freed_bytes = self.freed_bytes.saturating_add(freed);
    }
}

impl HistoryStore {
    /// Apply automatic cleanup. Starred captures are never removed. A row that
    /// cannot be read (corrupt mode or path) is logged by id, skipped and left in
    /// place, so it does not stop the rest of the cleanup.
    pub fn purge(&self, policy: &PurgePolicy, now_ms: i64) -> Result<PurgeReport> {
        let mut report = PurgeReport::default();
        if let Some(days) = policy.max_age_days {
            let cutoff = now_ms - i64::from(days) * DAY_MS;
            let old = self.ids(
                "SELECT id FROM captures WHERE starred = 0 AND created_at < ?1",
                [cutoff],
            )?;
            for id in old {
                if let Some(freed) = self.delete_or_skip(id)? {
                    report.add(freed);
                }
            }
        }
        if let Some(limit) = policy.max_size_bytes {
            let mut total = self.total_size()?;
            if total > limit {
                let oldest_first = self.ids(
                    "SELECT id FROM captures WHERE starred = 0 ORDER BY created_at ASC, id ASC",
                    (),
                )?;
                for id in oldest_first {
                    if total <= limit {
                        break;
                    }
                    let Some(freed) = self.delete_or_skip(id)? else {
                        continue;
                    };
                    total = total.saturating_sub(freed);
                    report.add(freed);
                }
            }
        }
        Ok(report)
    }

    /// Manual "Clear all" from Settings (UI confirms first). Unreadable rows are
    /// skipped the same way as in `purge`.
    pub fn clear_all(&self, include_starred: bool) -> Result<PurgeReport> {
        let sql = if include_starred {
            "SELECT id FROM captures"
        } else {
            "SELECT id FROM captures WHERE starred = 0"
        };
        let mut report = PurgeReport::default();
        for id in self.ids(sql, ())? {
            if let Some(freed) = self.delete_or_skip(id)? {
                report.add(freed);
            }
        }
        Ok(report)
    }

    /// `Some(bytes freed)` on success; `None` when the row is unreadable (logged by id).
    /// Every other error propagates.
    fn delete_or_skip(&self, id: i64) -> Result<Option<u64>> {
        match self.delete(id) {
            Ok(freed) => Ok(Some(freed)),
            Err(Error::Db(rusqlite::Error::FromSqlConversionFailure(..))) => {
                tracing::warn!(id, "skipping unreadable history row");
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    fn ids(&self, sql: &str, params: impl rusqlite::Params) -> Result<Vec<i64>> {
        let mut stmt = self.conn.prepare(sql)?;
        let ids = stmt
            .query_map(params, |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<i64>>>()?;
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::{DAY, T, add, store};
    use crate::mode::CaptureMode;

    #[test]
    fn age_limit_removes_old_unstarred_only() {
        let (_d, mut s) = store();
        let old = add(&mut s, T - 40 * DAY, CaptureMode::Region);
        let old_starred = add(&mut s, T - 40 * DAY, CaptureMode::Region);
        let recent = add(&mut s, T - DAY, CaptureMode::Region);
        s.set_starred(old_starred.id, true).unwrap();
        let report = s
            .purge(
                &PurgePolicy {
                    max_age_days: Some(30),
                    max_size_bytes: None,
                },
                T,
            )
            .unwrap();
        assert_eq!(
            report,
            PurgeReport {
                deleted: 1,
                freed_bytes: 5
            }
        );
        assert!(s.get(old.id).unwrap().is_none());
        assert!(!old.image_path.exists());
        assert!(s.get(old_starred.id).unwrap().is_some());
        assert!(s.get(recent.id).unwrap().is_some());
    }

    #[test]
    fn size_limit_removes_oldest_first() {
        let (_d, mut s) = store();
        let a = add(&mut s, T - 3 * DAY, CaptureMode::Region);
        let b = add(&mut s, T - 2 * DAY, CaptureMode::Region);
        let c = add(&mut s, T - DAY, CaptureMode::Region);
        let report = s
            .purge(
                &PurgePolicy {
                    max_age_days: None,
                    max_size_bytes: Some(10),
                },
                T,
            )
            .unwrap();
        assert_eq!(report.deleted, 1);
        assert!(s.get(a.id).unwrap().is_none());
        assert!(s.get(b.id).unwrap().is_some() && s.get(c.id).unwrap().is_some());
        assert_eq!(s.total_size().unwrap(), 10);
    }

    #[test]
    fn size_limit_skips_starred_even_if_still_over() {
        let (_d, mut s) = store();
        let a = add(&mut s, T - 3 * DAY, CaptureMode::Region);
        add(&mut s, T - 2 * DAY, CaptureMode::Region);
        add(&mut s, T - DAY, CaptureMode::Region);
        s.set_starred(a.id, true).unwrap();
        let report = s
            .purge(
                &PurgePolicy {
                    max_age_days: None,
                    max_size_bytes: Some(1),
                },
                T,
            )
            .unwrap();
        assert_eq!(report.deleted, 2);
        assert_eq!(
            s.list(&Default::default())
                .unwrap()
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            vec![a.id]
        );
    }

    #[test]
    fn empty_policy_does_nothing() {
        let (_d, mut s) = store();
        add(&mut s, T - 400 * DAY, CaptureMode::Region);
        assert_eq!(
            s.purge(&PurgePolicy::default(), T).unwrap(),
            PurgeReport::default()
        );
    }

    #[test]
    fn policy_from_settings_converts_megabytes() {
        let p = PurgePolicy::from(&crate::settings::HistorySettings::default());
        assert_eq!(
            p,
            PurgePolicy {
                max_age_days: Some(30),
                max_size_bytes: Some(2048 * 1024 * 1024)
            }
        );
    }

    #[test]
    fn clear_all_respects_starred_flag() {
        let (_d, mut s) = store();
        let a = add(&mut s, T, CaptureMode::Region);
        add(&mut s, T + 1, CaptureMode::Region);
        s.set_starred(a.id, true).unwrap();
        assert_eq!(s.clear_all(false).unwrap().deleted, 1);
        assert!(s.get(a.id).unwrap().is_some());
        assert_eq!(s.clear_all(true).unwrap().deleted, 1);
        assert_eq!(s.total_size().unwrap(), 0);
    }

    #[test]
    fn saturating_megabytes_never_wrap() {
        let h = HistorySettings {
            max_size_mb: Some(u64::MAX),
            ..HistorySettings::default()
        };
        assert_eq!(PurgePolicy::from(&h).max_size_bytes, Some(u64::MAX));
    }

    fn corrupt_mode(s: &HistoryStore, id: i64) {
        s.conn
            .execute("UPDATE captures SET mode = 'bogus' WHERE id = ?1", [id])
            .unwrap();
    }

    fn row_count(s: &HistoryStore, id: i64) -> i64 {
        s.conn
            .query_row("SELECT COUNT(*) FROM captures WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap()
    }

    #[test]
    fn purge_skips_unreadable_row_and_continues() {
        let (_d, mut s) = store();
        let bad = add(&mut s, T - 40 * DAY, CaptureMode::Region);
        let good = add(&mut s, T - 40 * DAY, CaptureMode::Region);
        corrupt_mode(&s, bad.id);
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
        assert!(s.get(good.id).unwrap().is_none());
        assert_eq!(row_count(&s, bad.id), 1);
    }

    #[test]
    fn clear_all_skips_unreadable_row_and_continues() {
        let (_d, mut s) = store();
        let bad = add(&mut s, T, CaptureMode::Region);
        let good = add(&mut s, T + 1, CaptureMode::Region);
        corrupt_mode(&s, bad.id);
        let report = s.clear_all(true).unwrap();
        assert_eq!(report.deleted, 1);
        assert!(s.get(good.id).unwrap().is_none());
        assert_eq!(row_count(&s, bad.id), 1);
    }
}
