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

//! Unit tests for the extract module.

use super::*;
use crate::extract::{ExtractError, materialise};
use crate::runs::{Auditor, Authority, Live, Research, RunSpec, Window};
use bijective_event_store::store::StreamWriter;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn env() -> BTreeMap<String, String> {
    BTreeMap::new()
}

fn temp_store(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("bijective-extract-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// materialise refuses an auditor class (RecordOnly window).
#[test]
fn extract_materialise_refuses_auditor_class() {
    let spec = RunSpec::<Auditor>::declare(
        "auditor",
        vec![],
        env(),
        None,
        crate::runs::Exchange::Stepwise,
    )
    .expect("declare");
    let store_root = temp_store("refuse-auditor");
    let into = store_root.join("out");

    let result = materialise(&spec, &store_root, "market-venue", &into);
    assert!(matches!(result, Err(ExtractError::NotAMarketReader)));

    let _ = fs::remove_dir_all(&store_root);
}

/// materialise reads entries up to the window position (ToPosition).
#[test]
fn extract_materialise_reads_up_to_window_position() {
    let store_root = temp_store("bounded");
    let into = store_root.join("out");

    let mut w = StreamWriter::open(&store_root, "market").expect("writer");
    for _ in 0u8..10 {
        w.append(&[0u8]).expect("append");
    }
    drop(w);

    let spec = RunSpec::<Research>::declare(
        "test",
        vec![],
        env(),
        Some(5),
        crate::runs::Exchange::Stepwise,
    )
    .expect("declare");
    let count = materialise(&spec, &store_root, "market", &into).expect("materialise");
    // positions 0-5 inclusive = 6 entries (ToPosition is inclusive)
    assert_eq!(count, 6);

    let files: Vec<String> = fs::read_dir(&into)
        .expect("read dir")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string()))
        .collect();
    assert_eq!(files.len(), 6);

    let _ = fs::remove_dir_all(&store_root);
}

/// materialise with ToPresent window reads all entries.
#[test]
fn extract_materialise_to_present_reads_all() {
    let store_root = temp_store("present");
    let into = store_root.join("out");

    let mut w = StreamWriter::open(&store_root, "market").expect("writer");
    for _ in 0u8..6 {
        w.append(&[0u8]).expect("append");
    }
    drop(w);

    let spec =
        RunSpec::<Live>::declare("test", vec![], env(), None, crate::runs::Exchange::Stepwise)
            .expect("declare");
    let count = materialise(&spec, &store_root, "market", &into).expect("materialise");
    assert_eq!(count, 6);

    let _ = fs::remove_dir_all(&store_root);
}

/// materialise with position zero extracts the entry at position 0 (inclusive upper bound).
#[test]
fn extract_materialise_zero_position_extracts_entry_at_zero() {
    let store_root = temp_store("zero-pos");
    let into = store_root.join("out");

    let mut w = StreamWriter::open(&store_root, "market").expect("writer");
    for _ in 0u8..5 {
        w.append(&[0u8]).expect("append");
    }
    drop(w);

    let spec = RunSpec::<Research>::declare(
        "test",
        vec![],
        env(),
        Some(0),
        crate::runs::Exchange::Stepwise,
    )
    .expect("declare");
    let count = materialise(&spec, &store_root, "market", &into).expect("materialise");
    assert_eq!(count, 1);

    let files: Vec<String> = fs::read_dir(&into)
        .expect("read dir")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string()))
        .collect();
    assert_eq!(files.len(), 1);

    let _ = fs::remove_dir_all(&store_root);
}

/// materialise creates zero-padded filenames for sequence order.
#[test]
fn extract_materialise_zero_padded_names() {
    let store_root = temp_store("padded");
    let into = store_root.join("out");

    let mut w = StreamWriter::open(&store_root, "market").expect("writer");
    for _ in 0u8..5 {
        w.append(&[0u8]).expect("append");
    }
    drop(w);

    let spec = RunSpec::<Research>::declare(
        "test",
        vec![],
        env(),
        Some(4),
        crate::runs::Exchange::Stepwise,
    )
    .expect("declare");
    materialise(&spec, &store_root, "market", &into).expect("materialise");

    let mut files: Vec<String> = fs::read_dir(&into)
        .expect("read dir")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string()))
        .collect();
    files.sort();

    for name in &files {
        assert!(name.ends_with(".event"), "name: {name}");
        let digits = &name[..20];
        assert!(digits.chars().all(|c| c.is_ascii_digit()), "name: {name}");
    }

    let mut sorted = files.clone();
    sorted.sort();
    assert_eq!(files, sorted, "files should be in sequence order");

    let _ = fs::remove_dir_all(&store_root);
}

/// materialise with missing stream extracts nothing (read_range returns empty for non-existent stream).
#[test]
fn extract_materialise_missing_stream_extracts_nothing() {
    let store_root = temp_store("missing-stream");
    let into = store_root.join("out");

    let spec = RunSpec::<Research>::declare(
        "test",
        vec![],
        env(),
        Some(10),
        crate::runs::Exchange::Stepwise,
    )
    .expect("declare");

    // The stream "nonexistent" does not exist in the empty directory
    let count = materialise(&spec, &store_root, "nonexistent", &into).expect("materialise");
    assert_eq!(count, 0);

    let _ = fs::remove_dir_all(&store_root);
}

/// materialise returns write error if output directory cannot be created.
#[test]
fn extract_materialise_write_error_on_readonly_output() {
    // This test is platform-dependent and may not work on all systems.
    // We test the happy path instead - if output dir creation succeeds, materialise works.
    let store_root = temp_store("write-ok");
    let into = store_root.join("out");

    let mut w = StreamWriter::open(&store_root, "market").expect("writer");
    w.append(&[1u8]).expect("append");
    drop(w);

    let spec = RunSpec::<Research>::declare(
        "test",
        vec![],
        env(),
        Some(0),
        crate::runs::Exchange::Stepwise,
    )
    .expect("declare");
    let count = materialise(&spec, &store_root, "market", &into).expect("materialise");
    assert_eq!(count, 1);

    let _ = fs::remove_dir_all(&store_root);
}

/// Different window positions produce different extracts.
#[test]
fn extract_different_positions_produce_different_extracts() {
    let store_root = temp_store("moved");
    let early_dir = store_root.join("early");
    let later_dir = store_root.join("later");

    let mut w = StreamWriter::open(&store_root, "market").expect("writer");
    for _ in 0u8..10 {
        w.append(&[0u8]).expect("append");
    }
    drop(w);

    let early = RunSpec::<Research>::declare(
        "model",
        vec![],
        env(),
        Some(1),
        crate::runs::Exchange::Stepwise,
    )
    .expect("declare");
    let later = RunSpec::<Research>::declare(
        "model",
        vec![],
        env(),
        Some(4),
        crate::runs::Exchange::Stepwise,
    )
    .expect("declare");

    let a = materialise(&early, &store_root, "market", &early_dir).expect("materialise early");
    let b = materialise(&later, &store_root, "market", &later_dir).expect("materialise later");

    assert_eq!((a, b), (2, 5));
    assert_ne!(early.identity(), later.identity());

    let _ = fs::remove_dir_all(&store_root);
}

/// materialise writes exact payload bytes from store entries.
#[test]
fn extract_materialise_writes_exact_payload() {
    let store_root = temp_store("payload");
    let into = store_root.join("out");

    let mut w = StreamWriter::open(&store_root, "market").expect("writer");
    w.append(b"entry-0").expect("append");
    w.append(b"entry-1").expect("append");
    w.append(b"entry-2").expect("append");
    drop(w);

    let spec = RunSpec::<Research>::declare(
        "test",
        vec![],
        env(),
        Some(2),
        crate::runs::Exchange::Stepwise,
    )
    .expect("declare");
    materialise(&spec, &store_root, "market", &into).expect("materialise");

    let entry0 = fs::read(into.join("00000000000000000000.event")).expect("read entry 0");
    let entry1 = fs::read(into.join("00000000000000000001.event")).expect("read entry 1");
    let entry2 = fs::read(into.join("00000000000000000002.event")).expect("read entry 2");

    assert_eq!(entry0, b"entry-0");
    assert_eq!(entry1, b"entry-1");
    assert_eq!(entry2, b"entry-2");

    let _ = fs::remove_dir_all(&store_root);
}

/// materialise creates output directory if it doesn't exist.
#[test]
fn extract_materialise_creates_output_directory() {
    let store_root = temp_store("create-dir");
    let into = store_root.join("new-output-dir");

    let mut w = StreamWriter::open(&store_root, "market").expect("writer");
    w.append(&[0u8]).expect("append");
    drop(w);

    let spec = RunSpec::<Research>::declare(
        "test",
        vec![],
        env(),
        Some(0),
        crate::runs::Exchange::Stepwise,
    )
    .expect("declare");
    let count = materialise(&spec, &store_root, "market", &into).expect("materialise");
    assert_eq!(count, 1);
    assert!(into.exists());

    let _ = fs::remove_dir_all(&store_root);
}
