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

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::error::ArchiveError;
use crate::manifest::{self, Entry, FileEntry};

/// 2026-11-03 00:00:00 UTC.
const DAY: i128 = 1_793_664_000_000_000_000;

fn root(name: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("bl-manifest-{}-{name}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn file_entry(path: &str, table: &str, rows: u64, bytes: u64) -> FileEntry {
    FileEntry { table: table.into(), path: path.into(), rows, bytes, sha256: "deadbeef".into() }
}

#[test]
fn an_absent_manifest_reads_as_empty() {
    let r = root("absent");
    let entries = manifest::read(&r).unwrap();
    assert!(entries.is_empty());
}

#[test]
fn an_opened_event_is_written_and_read_back() {
    let r = root("opened");
    manifest::append(&r, &Entry::Opened { at_ns: DAY.to_string() }).unwrap();
    let entries = manifest::read(&r).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(matches!(&entries[0], Entry::Opened { at_ns } if *at_ns == DAY.to_string()));
}

#[test]
fn a_sealed_event_records_the_file_and_its_hash() {
    let r = root("sealed");
    let file = file_entry("book/date=2026-11-03/seg-1.parquet", "book", 100, 2048);
    manifest::append(&r, &Entry::Sealed { file: file.clone() }).unwrap();
    let entries = manifest::read(&r).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(matches!(&entries[0], Entry::Sealed { file: f } if *f == file));
}

#[test]
fn a_compacted_event_records_the_new_file_and_its_inputs() {
    let r = root("compacted");
    let file = file_entry("book/date=2026-11-03/compacted-1.parquet", "book", 200, 3072);
    let from = vec![
        "book/date=2026-11-03/seg-1.parquet".into(),
        "book/date=2026-11-03/seg-2.parquet".into(),
    ];
    manifest::append(&r, &Entry::Compacted { file: file.clone(), from: from.clone() }).unwrap();
    let entries = manifest::read(&r).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(
        matches!(&entries[0], Entry::Compacted { file: f, from: fr } if *f == file && *fr == from)
    );
}

#[test]
fn a_closed_event_marks_the_session_end() {
    let r = root("closed");
    manifest::append(&r, &Entry::Closed { at_ns: (DAY + 100).to_string() }).unwrap();
    let entries = manifest::read(&r).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(matches!(&entries[0], Entry::Closed { at_ns } if *at_ns == (DAY + 100).to_string()));
}

#[test]
fn multiple_events_are_appended_in_order() {
    let r = root("multi");
    manifest::append(&r, &Entry::Opened { at_ns: DAY.to_string() }).unwrap();
    manifest::append(&r, &Entry::Sealed { file: file_entry("book/a", "book", 1, 1) }).unwrap();
    manifest::append(&r, &Entry::Closed { at_ns: (DAY + 1).to_string() }).unwrap();
    let entries = manifest::read(&r).unwrap();
    assert_eq!(entries.len(), 3);
    assert!(matches!(&entries[0], Entry::Opened { .. }));
    assert!(matches!(&entries[1], Entry::Sealed { .. }));
    assert!(matches!(&entries[2], Entry::Closed { .. }));
}

#[test]
fn a_line_that_does_not_parse_is_refused() {
    let r = root("corrupt");
    manifest::append(&r, &Entry::Opened { at_ns: DAY.to_string() }).unwrap();
    std::fs::write(r.join("manifest.jsonl"), b"not json\n").unwrap();
    let err = manifest::read(&r).unwrap_err();
    assert!(matches!(err, ArchiveError::Manifest { .. }));
}

#[test]
fn empty_lines_are_ignored() {
    let r = root("empty-lines");
    manifest::append(&r, &Entry::Opened { at_ns: DAY.to_string() }).unwrap();
    std::fs::write(
        r.join("manifest.jsonl"),
        br#"{"event":"opened","at_ns":"1793664000000000000"}

{"event":"closed","at_ns":"1793664000000000100"}
"#,
    )
    .unwrap();
    let entries = manifest::read(&r).unwrap();
    assert_eq!(entries.len(), 2);
}

#[test]
fn live_files_tracks_sealed_files_in_order() {
    let entries = vec![
        Entry::Sealed { file: file_entry("book/a", "book", 1, 1) },
        Entry::Sealed { file: file_entry("book/b", "book", 1, 1) },
    ];
    let live = manifest::live_files(&entries);
    assert_eq!(live.len(), 2);
    let keys: Vec<_> = live.keys().cloned().collect();
    assert_eq!(keys, vec!["book/a", "book/b"]);
    assert_eq!(live["book/a"].0, 0);
    assert_eq!(live["book/b"].0, 1);
}

#[test]
fn live_files_removes_merged_inputs_on_compacted() {
    let entries = vec![
        Entry::Sealed { file: file_entry("book/a", "book", 1, 1) },
        Entry::Sealed { file: file_entry("book/b", "book", 1, 1) },
        Entry::Compacted {
            file: file_entry("book/c", "book", 2, 2),
            from: vec!["book/a".into(), "book/b".into()],
        },
    ];
    let live = manifest::live_files(&entries);
    assert_eq!(live.len(), 1);
    assert_eq!(live.keys().next().unwrap(), "book/c");
    assert_eq!(live["book/c"].0, 2);
}

#[test]
fn live_files_ignores_opened_and_closed_events() {
    let entries = vec![
        Entry::Opened { at_ns: DAY.to_string() },
        Entry::Sealed { file: file_entry("book/a", "book", 1, 1) },
        Entry::Closed { at_ns: (DAY + 1).to_string() },
    ];
    let live = manifest::live_files(&entries);
    assert_eq!(live.len(), 1);
    assert_eq!(live.keys().next().unwrap(), "book/a");
}

#[test]
fn last_session_closed_returns_true_when_closed_event_is_last() {
    let entries = vec![
        Entry::Opened { at_ns: DAY.to_string() },
        Entry::Closed { at_ns: (DAY + 1).to_string() },
    ];
    assert!(manifest::last_session_closed(&entries));
}

#[test]
fn last_session_closed_returns_false_when_opened_is_last() {
    let entries = vec![Entry::Opened { at_ns: DAY.to_string() }];
    assert!(!manifest::last_session_closed(&entries));
}

#[test]
fn last_session_closed_returns_true_when_no_events() {
    let entries = vec![];
    assert!(manifest::last_session_closed(&entries));
}

#[test]
fn last_session_closed_returns_false_when_only_sealed_and_compacted_after_opened() {
    let entries = vec![
        Entry::Opened { at_ns: DAY.to_string() },
        Entry::Sealed { file: file_entry("book/a", "book", 1, 1) },
        Entry::Compacted { file: file_entry("book/b", "book", 2, 2), from: vec!["book/a".into()] },
    ];
    assert!(!manifest::last_session_closed(&entries));
}

#[test]
fn sha256_hex_produces_lowercase_hex() {
    let hash = manifest::sha256_hex(b"test");
    assert_eq!(hash.len(), 64);
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(hash, "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08");
}

#[test]
fn file_entry_roundtrip_through_json() {
    let file = file_entry("book/date=2026-11-03/seg-1.parquet", "book", 42, 8192);
    let json = serde_json::to_string(&file).unwrap();
    let decoded: FileEntry = serde_json::from_str(&json).unwrap();
    assert_eq!(file, decoded);
}

#[test]
fn entry_roundtrip_through_json() {
    let entry = Entry::Sealed { file: file_entry("book/a", "book", 1, 1) };
    let json = serde_json::to_string(&entry).unwrap();
    let decoded: Entry = serde_json::from_str(&json).unwrap();
    assert_eq!(entry, decoded);
}
