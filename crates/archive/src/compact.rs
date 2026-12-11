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

//! Compaction: one partition's sealed segments merged into one file, proven equal before the
//! segments are removed.
//!
//! Order of steps, each safe to interrupt: write the merged file under its final name (through a
//! temporary one), read it back and compare every row with its inputs, append the manifest line
//! that supersedes the inputs, then delete them. Interrupted before the line, the merged file is
//! unlisted and the next open quarantines it. After the line, the inputs are unlisted.

use crate::columns::{Column, book_columns, book_rows_from, gap_columns, gap_rows_from};
use crate::error::ArchiveError;
use crate::facts::{fact_columns, fact_rows_from};
use crate::manifest::{self, Entry, FileEntry};
use crate::read::{live, read_book, read_facts, read_gaps};
use crate::table::{decode, encode};
use crate::writer::{ArchiveConfig, place, release_lock, take_lock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compacted {
    pub path: String,
    pub inputs: usize,
    pub rows: u64,
}

/// Precondition: no writer holds the venue (the lock is taken, so a running recorder refuses it).
/// `date` is `YYYY-MM-DD`. A partition with fewer than two live files has nothing to merge.
pub fn compact(
    config: &ArchiveConfig,
    table: &'static str,
    date: &str,
) -> Result<Compacted, ArchiveError> {
    let dir = config.venue_dir();
    take_lock(&dir)?;
    let done = merge(config, table, date);
    release_lock(&dir);
    done
}

fn merge(
    config: &ArchiveConfig,
    table: &'static str,
    date: &str,
) -> Result<Compacted, ArchiveError> {
    let dir = config.venue_dir();
    let partition = format!("{table}/date={date}/");
    let inputs: Vec<FileEntry> =
        live(config, table)?.into_iter().filter(|f| f.path.starts_with(&partition)).collect();
    if inputs.len() < 2 {
        return Err(ArchiveError::NothingToCompact { partition });
    }

    let groups =
        inputs.iter().map(|f| columns_of(config, table, &f.path)).collect::<Result<Vec<_>, _>>()?;
    let first = inputs[0].path.rsplit('/').next().unwrap_or("seg").trim_start_matches("seg-");
    let relative = format!("{partition}compacted-{first}");
    let path = dir.join(&relative);
    let meta = config.meta(table);
    let bytes = encode(&meta, &groups, &path)?;
    place(&path, &bytes)?;

    let rows = prove_equal(config, table, &inputs, &relative)?;
    let file = FileEntry {
        table: table.to_string(),
        path: relative.clone(),
        rows,
        bytes: bytes.len() as u64,
        sha256: manifest::sha256_hex(&bytes),
    };
    let from = inputs.iter().map(|f| f.path.clone()).collect();
    manifest::append(&dir, &Entry::Compacted { file, from })?;
    for f in &inputs {
        let input = dir.join(&f.path);
        std::fs::remove_file(&input).map_err(|e| ArchiveError::io(&input, e))?;
    }
    Ok(Compacted { path: relative, inputs: inputs.len(), rows })
}

/// Re-encoded from the rows rather than copied as bytes, so the merged file is checked by the same
/// reader every consumer uses.
fn columns_of(
    config: &ArchiveConfig,
    table: &'static str,
    relative: &str,
) -> Result<Vec<Column>, ArchiveError> {
    let path = config.venue_dir().join(relative);
    let corrupt = |e| ArchiveError::corrupt(&path, e);
    let groups = decode(&config.meta(table), &path)?;
    Ok(match table {
        "book" => {
            let rows = groups.iter().map(|g| book_rows_from(g)).collect::<Result<Vec<_>, _>>();
            book_columns(&rows.map_err(corrupt)?.concat())
        }
        "facts" => {
            let rows = groups.iter().map(|g| fact_rows_from(g)).collect::<Result<Vec<_>, _>>();
            fact_columns(&rows.map_err(corrupt)?.concat())
        }
        _ => {
            let rows = groups.iter().map(|g| gap_rows_from(g)).collect::<Result<Vec<_>, _>>();
            gap_columns(&rows.map_err(corrupt)?.concat())
        }
    })
}

fn prove_equal(
    config: &ArchiveConfig,
    table: &'static str,
    inputs: &[FileEntry],
    merged: &str,
) -> Result<u64, ArchiveError> {
    let rows = match table {
        "book" => same_rows(inputs, merged, |p| read_book(config, p))?,
        "facts" => same_rows(inputs, merged, |p| read_facts(config, p))?,
        _ => same_rows(inputs, merged, |p| read_gaps(config, p))?,
    };
    // Left unlisted on refusal: the next open quarantines it, and the inputs stay the archive.
    rows.ok_or_else(|| {
        ArchiveError::corrupt(
            &config.venue_dir().join(merged),
            "the merged file does not hold its inputs' rows",
        )
    })
}

/// The merged rows, counted, when they equal the inputs' rows in order. `None` otherwise.
fn same_rows<T: PartialEq>(
    inputs: &[FileEntry],
    merged: &str,
    read: impl Fn(&str) -> Result<Vec<T>, ArchiveError>,
) -> Result<Option<u64>, ArchiveError> {
    let mut expected = Vec::new();
    for f in inputs {
        expected.extend(read(&f.path)?);
    }
    let found = read(merged)?;
    Ok((expected == found).then_some(found.len() as u64))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};

    use bijective_model::market::{
        BookDelta, BookLevel, BookSide, BookSnapshot, ExchangeTime, LevelChange, MarketFact,
        MarketRecord,
    };
    use bijective_model::{Sequence, VenueSymbol};

    use crate::compact;
    use crate::writer::{ArchiveConfig, ArchiveWriter};

    /// 2026-11-03 00:00:00 UTC.
    const DAY: i128 = 1_793_664_000_000_000_000;
    const MINUTE: i128 = 60_000_000_000;

    fn root(name: &str) -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("bl-compact-{}-{name}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn config(root: &Path) -> ArchiveConfig {
        ArchiveConfig {
            root: root.to_path_buf(),
            venue: "venue-a".into(),
            price_scale: 2,
            quantity_scale: 3,
        }
    }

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

    fn session(root: &Path, records: &[MarketRecord]) -> crate::ArchiveCounts {
        let (mut w, _) = ArchiveWriter::open(config(root), DAY).expect("open");
        w.mark_gap(crate::rows::GapRow::new(0, DAY, crate::rows::GapKind::SessionStarted, "").unwrap()).unwrap();
        for (seq, r) in records.iter().enumerate() {
            w.append_record(r, seq as u64 + 1, 0).expect("append");
        }
        w.close(DAY + 10 * MINUTE).expect("close")
    }

    fn two_windows() -> Vec<MarketRecord> {
        vec![
            snapshot(
                DAY + 1,
                vec![level(10_000, 1_000), level(9_990, 2_000)],
                vec![level(10_010, 500)],
            ),
            delta(DAY + 2, vec![LevelChange::Remove { side: BookSide::Bid, price_scaled: 9_990 }]),
            delta(
                DAY + MINUTE + 1,
                vec![LevelChange::Set {
                    side: BookSide::Ask,
                    price_scaled: 10_020,
                    quantity_scaled: 1,
                }],
            ),
        ]
    }

    #[test]
    fn compact_returns_error_when_fewer_than_two_live_files() {
        let r = root("single-file");
        let records = vec![snapshot(DAY + 1, vec![level(10_000, 1_000)], vec![level(10_010, 500)])];
        session(&r, &records);
        let err = compact::compact(&config(&r), "book", "2026-11-03").unwrap_err();
        assert!(matches!(err, crate::error::ArchiveError::NothingToCompact { .. }));
    }

    #[test]
    fn compact_merges_two_segments_into_one() {
        let r = root("merge-two");
        session(&r, &two_windows());
        let done = compact::compact(&config(&r), "book", "2026-11-03").unwrap();
        assert_eq!(done.inputs, 2);
        assert_eq!(done.rows, 5);
        assert!(done.path.starts_with("book/date=2026-11-03/compacted-"));
    }

    #[test]
    fn compacted_file_reads_back_identical_rows() {
        let r = root("verify-rows");
        session(&r, &two_windows());
        let before = crate::read::all_book_rows(&config(&r)).unwrap();
        compact::compact(&config(&r), "book", "2026-11-03").unwrap();
        let after = crate::read::all_book_rows(&config(&r)).unwrap();
        assert_eq!(after, before);
    }

    #[test]
    fn compact_replaces_live_files_with_one_compacted_file() {
        let r = root("live-files");
        session(&r, &two_windows());
        let live_before = crate::read::live(&config(&r), "book").unwrap();
        assert_eq!(live_before.len(), 2);
        compact::compact(&config(&r), "book", "2026-11-03").unwrap();
        let live_after = crate::read::live(&config(&r), "book").unwrap();
        assert_eq!(live_after.len(), 1);
        assert!(live_after[0].path.contains("compacted-"));
    }

    #[test]
    fn compact_manifest_line_supersedes_inputs() {
        let r = root("manifest");
        session(&r, &two_windows());
        compact::compact(&config(&r), "book", "2026-11-03").unwrap();
        let entries = crate::manifest::read(&config(&r).venue_dir()).unwrap();
        let compacted = entries.iter().find(|e| matches!(e, crate::manifest::Entry::Compacted { .. }));
        assert!(compacted.is_some());
        if let Some(crate::manifest::Entry::Compacted { from, .. }) = compacted {
            assert_eq!(from.len(), 2);
        }
    }

    #[test]
    fn compact_inputs_are_removed_after_manifest_line() {
        let r = root("remove-inputs");
        session(&r, &two_windows());
        let inputs: Vec<String> =
            crate::read::live(&config(&r), "book").unwrap().into_iter().map(|f| f.path).collect();
        compact::compact(&config(&r), "book", "2026-11-03").unwrap();
        for input in inputs {
            assert!(!config(&r).venue_dir().join(&input).exists(), "input {input} should be removed");
        }
    }

    #[test]
    fn compact_verify_fails_on_corrupted_input_file() {
        let r = root("corrupt-input");
        session(&r, &two_windows());
        // Corrupt one of the input files before compact
        let inputs: Vec<String> =
            crate::read::live(&config(&r), "book").unwrap().into_iter().map(|f| f.path).collect();
        let path = config(&r).venue_dir().join(&inputs[0]);
        let mut bytes = std::fs::read(&path).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        std::fs::write(&path, &bytes).unwrap();
        // Compact should fail during verification with a Parquet error
        let err = compact::compact(&config(&r), "book", "2026-11-03").unwrap_err();
        assert!(matches!(err, crate::error::ArchiveError::Parquet { .. }));
    }

    #[test]
    fn compact_refused_when_writer_holds_lock() {
        let r = root("locked");
        session(&r, &two_windows());
        let (w, _) = ArchiveWriter::open(config(&r), DAY + MINUTE).unwrap();
        let err = compact::compact(&config(&r), "book", "2026-11-03").unwrap_err();
        assert!(matches!(err, crate::error::ArchiveError::Locked { .. }));
        w.close(DAY + 2 * MINUTE).unwrap();
    }

    #[test]
    fn compact_works_on_facts_table() {
        let r = root("facts-table");
        let (mut w, _) = ArchiveWriter::open(config(&r), DAY).unwrap();
        let fact = MarketRecord {
            instrument: VenueSymbol::new("BTCUSDT"),
            exchange_time: ExchangeTime::At { at_ns: DAY - 1_000 },
            received_at_ns: DAY + 1,
            fact: MarketFact::Trade(bijective_model::market::Trade {
                trade_id: "t-1".into(),
                aggressor: bijective_model::market::Aggressor::Buyer,
                price_scaled: 1_000_050,
                quantity_scaled: 7,
            }),
        };
        w.append_record(&fact, 1, 0).unwrap();
        let fact2 = MarketRecord {
            instrument: VenueSymbol::new("BTCUSDT"),
            exchange_time: ExchangeTime::At { at_ns: DAY + MINUTE - 1_000 },
            received_at_ns: DAY + MINUTE + 1,
            fact: MarketFact::Trade(bijective_model::market::Trade {
                trade_id: "t-2".into(),
                aggressor: bijective_model::market::Aggressor::Seller,
                price_scaled: 1_000_060,
                quantity_scaled: 3,
            }),
        };
        w.append_record(&fact2, 2, 0).unwrap();
        w.close(DAY + 2 * MINUTE).unwrap();
        let before = crate::read::all_fact_rows(&config(&r)).unwrap();
        compact::compact(&config(&r), "facts", "2026-11-03").unwrap();
        let after = crate::read::all_fact_rows(&config(&r)).unwrap();
        assert_eq!(after, before);
    }

    #[test]
    fn compact_works_on_gaps_table() {
        let r = root("gaps-table");
        let (mut w, _) = ArchiveWriter::open(config(&r), DAY).unwrap();
        w.mark_gap(
            crate::rows::GapRow::new(0, DAY, crate::rows::GapKind::SessionStarted, "start").unwrap(),
        )
        .unwrap();
        // Seal the segment to force the next gap into a new file
        w.seal_segment().unwrap();
        w.mark_gap(
            crate::rows::GapRow::new(1, DAY + MINUTE, crate::rows::GapKind::ContinuityLost, "gap")
                .unwrap(),
        )
        .unwrap();
        w.close(DAY + 2 * MINUTE).unwrap();
        let before = crate::read::all_gap_rows(&config(&r)).unwrap();
        compact::compact(&config(&r), "gaps", "2026-11-03").unwrap();
        let after = crate::read::all_gap_rows(&config(&r)).unwrap();
        assert_eq!(after, before);
    }

    #[test]
    fn compact_returns_nothing_to_compact_for_unknown_partition() {
        let r = root("unknown-partition");
        session(&r, &two_windows());
        let err = compact::compact(&config(&r), "book", "2026-11-04").unwrap_err();
        assert!(matches!(err, crate::error::ArchiveError::NothingToCompact { .. }));
    }
}

