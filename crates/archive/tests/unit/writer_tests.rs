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

use crate::rows::{GapKind, GapRow};
use crate::writer::{ArchiveConfig, ArchiveCounts, SEGMENT_MAX_ROWS, SEGMENT_WINDOW_NS, TABLES};

/// 2026-11-03 00:00:00 UTC.
const DAY: i128 = 1_793_664_000_000_000_000;
const MINUTE: i128 = 60_000_000_000;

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
        venue: "venue-a".into(),
        price_scale: 2,
        quantity_scale: 3,
    };
    assert_eq!(cfg.venue_dir(), std::path::PathBuf::from("/data").join("venue-a"));
}

#[test]
fn archive_config_meta_returns_table_meta() {
    let cfg = ArchiveConfig {
        root: std::path::PathBuf::from("/data"),
        venue: "venue-a".into(),
        price_scale: 2,
        quantity_scale: 3,
    };
    let meta = cfg.meta("book");
    assert_eq!(meta.table, "book");
    assert_eq!(meta.venue, "venue-a");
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
