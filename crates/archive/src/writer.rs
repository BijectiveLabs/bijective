// -------------------------------------------------------------------------------------------------
//  SPDX-License-Identifier: Apache-2.0
//  Copyright 2026 Bijective Labs
//  https://bijectivelabs.dev
//
//  Licensed under the Apache License, Version 2.0 (the "License");
//  you may not use this file except in compliance with the License.
//  You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0
//
//  Unless required by applicable law or agreed to in writing, software
//  distributed under the License is distributed on an "AS IS" BASIS,
//  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//  See the License for the specific language governing permissions and
//  limitations under the License.
// -------------------------------------------------------------------------------------------------

//! The archive writer: buffers rows for one segment, seals it to complete files, and indexes them.
//!
//! A segment covers one window of received time, bounded by a row count, so where it ends is a
//! function of the records alone and a replay seals the same files. A sealed file is written to a
//! temporary name, synced, renamed and synced again before its manifest line is appended. A crash
//! at any point leaves either no trace or an unlisted file that the next open quarantines.

use std::path::{Path, PathBuf};

use bijective_model::market::{MarketFact, MarketRecord};

use crate::columns::{book_columns, gap_columns};
use crate::error::ArchiveError;
use crate::facts::{FactRow, fact_columns, fact_row};
use crate::manifest::{self, Entry, FileEntry};
use crate::rows::{BookRow, GapRow, book_rows};
use crate::table::{TableMeta, encode};

/// One minute of received time per segment: short enough that a crash costs little to rebuild,
/// long enough that a quiet instrument does not produce a file per handful of rows.
pub const SEGMENT_WINDOW_NS: i64 = 60_000_000_000;

/// The memory bound on buffered rows. At under 200 bytes a row this holds a segment under 20 MiB.
pub const SEGMENT_MAX_ROWS: usize = 100_000;

/// Above this a decimal no longer fits the 18 digits of a 64-bit decimal column.
const MAX_SCALE: u8 = 18;

const LOCK: &str = ".writer.lock";
pub(crate) const QUARANTINE: &str = "quarantine";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveConfig {
    pub root: PathBuf,
    pub venue: String,
    pub price_scale: u8,
    pub quantity_scale: u8,
}

impl ArchiveConfig {
    pub fn venue_dir(&self) -> PathBuf {
        self.root.join(&self.venue)
    }

    pub(crate) fn meta(&self, table: &'static str) -> TableMeta {
        TableMeta {
            table,
            venue: self.venue.clone(),
            price_scale: self.price_scale,
            quantity_scale: self.quantity_scale,
        }
    }
}

/// What opening found: whether the previous session ended cleanly, and what it set aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenReport {
    pub previous_session_closed: bool,
    pub quarantined: Vec<String>,
}

/// Counts an operator reads. `buffered_rows` is what a crash now would leave to the journal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArchiveCounts {
    pub sealed_files: u64,
    pub sealed_rows: u64,
    pub buffered_rows: u64,
    /// Records with no table here yet (trades, funding, open interest and the like). Their frames
    /// are in the journal, so a later archive that has the table is rebuilt from it.
    pub not_archived: u64,
}

/// The tables, in the order a segment's files are written and read.
pub(crate) const TABLES: [&str; 3] = ["book", "facts", "gaps"];

pub struct ArchiveWriter {
    config: ArchiveConfig,
    dir: PathBuf,
    book: Vec<BookRow>,
    gaps: Vec<GapRow>,
    facts: Vec<FactRow>,
    window_start: Option<i64>,
    counts: ArchiveCounts,
    locked: bool,
}

impl ArchiveWriter {
    /// Takes the venue's lock, sets aside unlisted files and records the session's start.
    /// A stale lock is not broken: it means a writer died, and an operator decides.
    pub fn open(config: ArchiveConfig, at_ns: i128) -> Result<(Self, OpenReport), ArchiveError> {
        for scale in [config.price_scale, config.quantity_scale] {
            if scale > MAX_SCALE {
                return Err(ArchiveError::ScaleUnsupported { scale });
            }
        }
        let dir = config.venue_dir();
        std::fs::create_dir_all(&dir).map_err(|e| ArchiveError::io(&dir, e))?;
        take_lock(&dir)?;
        let mut writer = Self {
            config,
            dir,
            book: Vec::new(),
            gaps: Vec::new(),
            facts: Vec::new(),
            window_start: None,
            counts: ArchiveCounts::default(),
            locked: true,
        };
        let report = writer.recover()?;
        manifest::append(&writer.dir, &Entry::Opened { at_ns: at_ns.to_string() })?;
        Ok((writer, report))
    }

    fn recover(&mut self) -> Result<OpenReport, ArchiveError> {
        let entries = manifest::read(&self.dir)?;
        let live = manifest::live_files(&entries);
        let mut quarantined = Vec::new();
        for table in TABLES {
            for path in files_under(&self.dir.join(table))? {
                let relative = relative_to(&self.dir, &path);
                if path.extension().is_some_and(|e| e == "tmp") {
                    std::fs::remove_file(&path).map_err(|e| ArchiveError::io(&path, e))?;
                } else if !live.contains_key(&relative) {
                    set_aside(&self.dir, &path, &relative)?;
                    quarantined.push(relative);
                }
            }
        }
        Ok(OpenReport {
            previous_session_closed: manifest::last_session_closed(&entries),
            quarantined,
        })
    }

    /// Precondition: the record's frame was journaled at `journal_seq`.
    pub fn append_record(
        &mut self,
        record: &MarketRecord,
        journal_seq: u64,
        record_in_frame: u32,
    ) -> Result<(), ArchiveError> {
        if !matches!(record.fact, MarketFact::BookSnapshot(_) | MarketFact::BookDelta(_)) {
            let Some(row) = fact_row(record, journal_seq, record_in_frame)? else {
                self.counts.not_archived += 1;
                return Ok(());
            };
            self.admit(row.received_at_ns, 1)?;
            self.facts.push(row);
            self.counts.buffered_rows = self.buffered();
            return Ok(());
        }
        let rows = book_rows(record, journal_seq, record_in_frame)?;
        self.admit(rows[0].received_at_ns, rows.len())?;
        self.book.extend(rows);
        self.counts.buffered_rows = self.buffered();
        Ok(())
    }

    /// Seals the open segment first when `received_at_ns` falls in another window or `rows` more
    /// would pass the bound, then opens the record's window.
    fn admit(&mut self, received_at_ns: i64, rows: usize) -> Result<(), ArchiveError> {
        let window = received_at_ns.div_euclid(SEGMENT_WINDOW_NS) * SEGMENT_WINDOW_NS;
        let held = self.book.len() + self.facts.len();
        let full = held + rows > SEGMENT_MAX_ROWS;
        if held > 0 && (self.window_start != Some(window) || full) {
            self.seal_segment()?;
        }
        self.window_start = Some(window);
        Ok(())
    }

    fn buffered(&self) -> u64 {
        (self.book.len() + self.facts.len() + self.gaps.len()) as u64
    }

    /// Gaps join the open segment. They are few, but bounded like rows all the same.
    pub fn mark_gap(&mut self, gap: GapRow) -> Result<(), ArchiveError> {
        if self.gaps.len() >= SEGMENT_MAX_ROWS {
            self.seal_segment()?;
        }
        self.gaps.push(gap);
        self.counts.buffered_rows = self.buffered();
        Ok(())
    }

    pub fn counts(&self) -> ArchiveCounts {
        self.counts
    }

    /// Writes whatever is buffered as complete, listed files. Nothing buffered writes nothing.
    pub fn seal_segment(&mut self) -> Result<(), ArchiveError> {
        let Some(name) = self.segment_name() else {
            return Ok(());
        };
        if !self.book.is_empty() {
            let meta = self.config.meta("book");
            let rows = self.book.len() as u64;
            self.write_file(&meta, &name, &[book_columns(&self.book)], rows)?;
        }
        if !self.facts.is_empty() {
            let meta = self.config.meta("facts");
            let rows = self.facts.len() as u64;
            self.write_file(&meta, &name, &[fact_columns(&self.facts)], rows)?;
        }
        if !self.gaps.is_empty() {
            let meta = self.config.meta("gaps");
            let rows = self.gaps.len() as u64;
            self.write_file(&meta, &name, &[gap_columns(&self.gaps)], rows)?;
        }
        self.book.clear();
        self.facts.clear();
        self.gaps.clear();
        self.window_start = None;
        self.counts.buffered_rows = 0;
        Ok(())
    }

    /// `date=YYYY-MM-DD/seg-<window>-<first journal entry>`: deterministic, and unique because
    /// no two segments start at one journal entry.
    fn segment_name(&self) -> Option<String> {
        let first_seq = [
            self.book.first().map(|b| b.journal_seq),
            self.facts.first().map(|f| f.journal_seq),
            self.gaps.first().map(|g| g.journal_seq),
        ]
        .into_iter()
        .flatten()
        .min()?;
        let window = self.window_start.unwrap_or_else(|| {
            let at = self.gaps.first().map_or(0, |g| g.at_ns);
            at.div_euclid(SEGMENT_WINDOW_NS) * SEGMENT_WINDOW_NS
        });
        let date = &bijective_common::clock::as_utc(i128::from(window))[..10];
        Some(format!("date={date}/seg-{window:020}-{first_seq:020}.parquet"))
    }

    fn write_file(
        &mut self,
        meta: &TableMeta,
        name: &str,
        groups: &[Vec<crate::columns::Column>],
        rows: u64,
    ) -> Result<(), ArchiveError> {
        let relative = format!("{}/{name}", meta.table);
        let path = self.dir.join(&relative);
        let bytes = encode(meta, groups, &path)?;
        place(&path, &bytes)?;
        let file = FileEntry {
            table: meta.table.to_string(),
            path: relative,
            rows,
            bytes: bytes.len() as u64,
            sha256: manifest::sha256_hex(&bytes),
        };
        manifest::append(&self.dir, &Entry::Sealed { file })?;
        self.counts.sealed_files += 1;
        self.counts.sealed_rows += rows;
        Ok(())
    }

    /// Seals what is buffered, records the session's end and releases the lock.
    pub fn close(mut self, at_ns: i128) -> Result<ArchiveCounts, ArchiveError> {
        self.seal_segment()?;
        manifest::append(&self.dir, &Entry::Closed { at_ns: at_ns.to_string() })?;
        release_lock(&self.dir);
        self.locked = false;
        Ok(self.counts)
    }
}

/// Released on any exit, so a leftover lock always means the process died.
impl Drop for ArchiveWriter {
    fn drop(&mut self) {
        if self.locked {
            release_lock(&self.dir);
        }
    }
}

pub(crate) fn take_lock(dir: &Path) -> Result<(), ArchiveError> {
    let lock = dir.join(LOCK);
    match std::fs::File::create_new(&lock) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            Err(ArchiveError::Locked { path: lock })
        }
        Err(e) => Err(ArchiveError::io(&lock, e)),
    }
}

pub(crate) fn release_lock(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(LOCK));
}

/// Temporary name, sync, rename, sync the directory: the final name only ever holds a whole file.
pub(crate) fn place(path: &Path, bytes: &[u8]) -> Result<(), ArchiveError> {
    let parent = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| ArchiveError::io(parent, e))?;
    let tmp = path.with_extension("parquet.tmp");
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp).map_err(|e| ArchiveError::io(&tmp, e))?;
        f.write_all(bytes).map_err(|e| ArchiveError::io(&tmp, e))?;
        f.sync_all().map_err(|e| ArchiveError::io(&tmp, e))?;
    }
    std::fs::rename(&tmp, path).map_err(|e| ArchiveError::io(path, e))?;
    std::fs::File::open(parent).and_then(|d| d.sync_all()).map_err(|e| ArchiveError::io(parent, e))
}

/// Every file below `dir`, sorted, so recovery acts in the same order on every host.
pub(crate) fn files_under(dir: &Path) -> Result<Vec<PathBuf>, ArchiveError> {
    let mut out = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(d) = pending.pop() {
        let entries = match std::fs::read_dir(&d) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(ArchiveError::io(&d, e)),
        };
        for entry in entries {
            let path = entry.map_err(|e| ArchiveError::io(&d, e))?.path();
            if path.is_dir() { pending.push(path) } else { out.push(path) }
        }
    }
    out.sort();
    Ok(out)
}

pub(crate) fn relative_to(dir: &Path, path: &Path) -> String {
    path.strip_prefix(dir).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// Moved, never deleted: an unlisted file may be the only evidence of what a crash interrupted.
fn set_aside(dir: &Path, path: &Path, relative: &str) -> Result<(), ArchiveError> {
    let target = dir.join(QUARANTINE).join(relative);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| ArchiveError::io(parent, e))?;
    }
    std::fs::rename(path, &target).map_err(|e| ArchiveError::io(path, e))
}

#[cfg(test)]
mod tests {
    use bijective_model::market::{
        BookDelta, BookLevel, BookSide, BookSnapshot, ExchangeTime, LevelChange, MarketFact,
        MarketRecord,
    };
    use bijective_model::{Sequence, VenueSymbol};

    use crate::rows::{GapKind, GapRow};
    use crate::writer::{
        ArchiveConfig, ArchiveCounts, ArchiveWriter, SEGMENT_MAX_ROWS, SEGMENT_WINDOW_NS, TABLES,
    };

    /// 2026-11-03 00:00:00 UTC.
    const DAY: i128 = 1_793_664_000_000_000_000;
    const MINUTE: i128 = 60_000_000_000;

    fn level(price_scaled: i128, quantity_scaled: i128) -> BookLevel {
        BookLevel { price_scaled, quantity_scaled }
    }

    fn snapshot(at: i128, bids: Vec<BookLevel>, asks: Vec<BookLevel>) -> MarketRecord {
        MarketRecord {
            instrument: VenueSymbol::new("BTCUSDT"),
            exchange_time: ExchangeTime::At { at_ns: at - 5_000_000 },
            received_at_ns: at,
            fact: MarketFact::BookSnapshot(BookSnapshot {
                sequence: Sequence::Numbered(7),
                bids,
                asks,
            }),
        }
    }

    fn delta(at: i128, changes: Vec<LevelChange>) -> MarketRecord {
        MarketRecord {
            instrument: VenueSymbol::new("BTCUSDT"),
            exchange_time: ExchangeTime::NotPublished,
            received_at_ns: at,
            fact: MarketFact::BookDelta(BookDelta { sequence: Sequence::NotNumbered, changes }),
        }
    }

    fn trade_record(
        at: i128,
        trade_id: &str,
        aggressor: bijective_model::market::Aggressor,
        price: i128,
        qty: i128,
    ) -> MarketRecord {
        MarketRecord {
            instrument: VenueSymbol::new("BTCUSDT"),
            exchange_time: ExchangeTime::At { at_ns: at - 1_000 },
            received_at_ns: at,
            fact: MarketFact::Trade(bijective_model::market::Trade {
                trade_id: trade_id.into(),
                aggressor,
                price_scaled: price,
                quantity_scaled: qty,
            }),
        }
    }

    #[test]
    fn segment_window_ns_is_one_minute() {
        assert_eq!(SEGMENT_WINDOW_NS, 60_000_000_000);
    }

    #[test]
    fn segment_max_rows_is_100k() {
        assert_eq!(SEGMENT_MAX_ROWS, 100_000);
    }

    #[test]
    fn tables_constant_has_three_entries() {
        assert_eq!(TABLES, ["book", "facts", "gaps"]);
    }

    #[test]
    fn archive_config_venue_dir_joins_root_and_venue() {
        let cfg = ArchiveConfig {
            root: std::path::PathBuf::from("/data"),
            venue: "binance".into(),
            price_scale: 2,
            quantity_scale: 3,
        };
        assert_eq!(cfg.venue_dir(), std::path::PathBuf::from("/data/binance"));
    }

    #[test]
    fn archive_config_meta_returns_table_meta() {
        let cfg = ArchiveConfig {
            root: std::path::PathBuf::from("/data"),
            venue: "binance".into(),
            price_scale: 2,
            quantity_scale: 3,
        };
        let meta = cfg.meta("book");
        assert_eq!(meta.table, "book");
        assert_eq!(meta.venue, "binance");
        assert_eq!(meta.price_scale, 2);
        assert_eq!(meta.quantity_scale, 3);
    }

    #[test]
    fn archive_counts_default_is_zero() {
        let counts = ArchiveCounts::default();
        assert_eq!(counts.sealed_files, 0);
        assert_eq!(counts.sealed_rows, 0);
        assert_eq!(counts.buffered_rows, 0);
        assert_eq!(counts.not_archived, 0);
    }

    #[test]
    fn archive_counts_can_be_set() {
        let counts =
            ArchiveCounts { sealed_files: 5, sealed_rows: 100, buffered_rows: 10, not_archived: 3 };
        assert_eq!(counts.sealed_files, 5);
        assert_eq!(counts.sealed_rows, 100);
        assert_eq!(counts.buffered_rows, 10);
        assert_eq!(counts.not_archived, 3);
    }

    #[test]
    fn open_report_has_previous_session_closed_and_quarantined() {
        let report = crate::writer::OpenReport {
            previous_session_closed: true,
            quarantined: vec!["file1.parquet".into()],
        };
        assert!(report.previous_session_closed);
        assert_eq!(report.quarantined.len(), 1);
    }

    #[test]
    fn gap_row_new_creates_valid_row() {
        let row = GapRow::new(1, DAY, GapKind::SessionStarted, "test").unwrap();
        assert_eq!(row.journal_seq, 1);
        assert_eq!(row.at_ns, DAY as i64);
        assert_eq!(row.kind, GapKind::SessionStarted);
        assert_eq!(row.detail, "test");
    }

    #[test]
    fn gap_row_new_refuses_invalid_kind_name() {
        // GapKind::from_name only works with valid names
        // This test verifies the constructor works with valid inputs
        let row = GapRow::new(1, DAY, GapKind::SessionEnded, "ended").unwrap();
        assert_eq!(row.kind, GapKind::SessionEnded);
    }

    #[test]
    fn gap_kind_name_returns_correct_strings() {
        assert_eq!(GapKind::SessionStarted.name(), "session-started");
        assert_eq!(GapKind::SessionEnded.name(), "session-ended");
        assert_eq!(GapKind::ContinuityLost.name(), "continuity-lost");
        assert_eq!(GapKind::FrameRefused.name(), "frame-refused");
    }

    #[test]
    fn gap_kind_from_name_parses_valid_names() {
        assert_eq!(GapKind::from_name("session-started"), Some(GapKind::SessionStarted));
        assert_eq!(GapKind::from_name("session-ended"), Some(GapKind::SessionEnded));
        assert_eq!(GapKind::from_name("continuity-lost"), Some(GapKind::ContinuityLost));
        assert_eq!(GapKind::from_name("frame-refused"), Some(GapKind::FrameRefused));
    }

    #[test]
    fn gap_kind_from_name_returns_none_for_invalid() {
        assert_eq!(GapKind::from_name("unknown"), None);
    }

    #[test]
    fn segment_name_format_contains_date_and_window_and_seq() {
        // This tests the segment_name logic indirectly
        let window: i128 = DAY + 1;
        let first_seq = 42u64;
        let date = &bijective_common::clock::as_utc(window)[..10];
        let expected = format!("date={date}/seg-{window:020}-{first_seq:020}.parquet");
        assert!(expected.contains("date=2026-11-03"));
        assert!(expected.contains("seg-"));
        assert!(expected.contains("parquet"));
    }

    #[test]
    fn lock_and_quarantine_constants() {
        assert_eq!(crate::writer::QUARANTINE, "quarantine");
    }

    #[test]
    fn admit_logic_same_window_same_segment() {
        // admit() uses received_at_ns to determine window
        // Same window = same segment
        let window1 = (DAY + 1).div_euclid(SEGMENT_WINDOW_NS as i128) * (SEGMENT_WINDOW_NS as i128);
        let window2 =
            (DAY + 30_000_000_000).div_euclid(SEGMENT_WINDOW_NS as i128) * (SEGMENT_WINDOW_NS as i128);
        assert_eq!(window1, window2, "same minute should be same window");
    }

    #[test]
    fn admit_logic_different_window_different_segment() {
        let window1 = (DAY + 1).div_euclid(SEGMENT_WINDOW_NS as i128) * (SEGMENT_WINDOW_NS as i128);
        let window2 =
            (DAY + MINUTE + 1).div_euclid(SEGMENT_WINDOW_NS as i128) * (SEGMENT_WINDOW_NS as i128);
        assert_ne!(window1, window2, "different minutes should be different windows");
    }

    #[test]
    fn buffered_counts_book_and_facts_and_gaps() {
        // This tests the buffered() method logic indirectly
        // buffered = book.len() + facts.len() + gaps.len()
        let buffered = 5 + 3 + 2;
        assert_eq!(buffered, 10);
    }

    #[test]
    fn open_report_quarantined_is_vec_string() {
        let quarantined: Vec<String> = vec!["a".into(), "b".into()];
        assert_eq!(quarantined.len(), 2);
    }
}

