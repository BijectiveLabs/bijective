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

//! Unit tests for the ledger module.

use super::*;
use crate::ledger::{Ledger, LedgerError, LedgerEvent, RUNS, Recorded, attribute, record};
use crate::runs::ledger::{ADMITTED_VERSION, Admitted, decode_admitted, encode_admitted};
use crate::runs::{ExitReason, RunLedgerEntry};
use bijective_event_store::digest::Digest;
use bijective_event_store::projection::Projection;
use bijective_event_store::store::StreamWriter;
use bijective_serialization::codec::{ClassId, DecodeError, Writer};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("bijective-ledger-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// record writes a run entry and returns the landed position (0-based).
#[test]
fn ledger_record_returns_landed_position() {
    let dir = temp_dir("record");
    let mut w = StreamWriter::open(&dir, RUNS).expect("writer");
    let entry = RunLedgerEntry {
        specification: Digest([1u8; 32]),
        class: "research".to_string(),
        started_ns: 1_788_000_000_000_000_000,
        ended_ns: 1_788_000_001_000_000_000,
        exit: ExitReason::Completed { status: 0 },
        emitted: Digest([9u8; 32]),
        strategy: Some(Digest([8u8; 32])),
        program: Some("/strategies/alpha.py".to_string()),
        content: Some(Digest([7u8; 32])),
    };

    let recorded = record(&entry, &mut w).expect("record");
    assert_eq!(recorded.at(), 0);

    let _ = std::fs::remove_dir_all(&dir);
}

/// attribute writes an admission and returns the landed position (0-based).
#[test]
fn ledger_attribute_returns_landed_position() {
    let dir = temp_dir("attribute");
    let mut w = StreamWriter::open(&dir, RUNS).expect("writer");

    let admitted = Admitted {
        specification: Digest([1u8; 32]),
        from: 1,
        through: 3,
        count: 3,
        proposals: "proposals".to_string(),
        market: "market-venue-a".to_string(),
        market_through: 100,
    };

    let landed = attribute(&admitted, &mut w).expect("attribute");
    assert_eq!(landed, 0);

    let _ = std::fs::remove_dir_all(&dir);
}

/// LedgerEvent::Ran decodes and applies correctly.
#[test]
fn ledger_event_ran_decode_apply() {
    let entry = RunLedgerEntry {
        specification: Digest([1u8; 32]),
        class: "research".to_string(),
        started_ns: 1,
        ended_ns: 2,
        exit: ExitReason::Completed { status: 0 },
        emitted: Digest([9u8; 32]),
        strategy: Some(Digest([8u8; 32])),
        program: None,
        content: None,
    };

    let payload = crate::runs::ledger::encode(&entry).expect("encode");

    let decoded = Ledger::decode(&payload).expect("decode");
    assert!(matches!(decoded, LedgerEvent::Ran(ref e) if e == &entry));

    let mut ledger = Ledger::default();
    ledger.apply(&decoded).expect("apply");

    assert_eq!(ledger.of(&Digest([1u8; 32])).len(), 1);
}

/// LedgerEvent::Admitted decodes and applies correctly.
#[test]
fn ledger_event_admitted_decode_apply() {
    let admitted = Admitted {
        specification: Digest([1u8; 32]),
        from: 1,
        through: 3,
        count: 3,
        proposals: "proposals".to_string(),
        market: "market-venue-a".to_string(),
        market_through: 100,
    };

    let payload = encode_admitted(&admitted).expect("encode");

    let decoded = Ledger::decode(&payload).expect("decode");
    assert!(matches!(decoded, LedgerEvent::Admitted(ref a) if a == &admitted));

    let mut ledger = Ledger::default();
    ledger.apply(&decoded).expect("apply");

    assert_eq!(ledger.admissions_of(&Digest([1u8; 32])).len(), 1);
}

/// Ledger::decode refuses unknown class.
#[test]
fn ledger_decode_refuses_unknown_class() {
    let mut w = Writer::new(ClassId::OrderIntent, 1);
    w.bytes(&[0u8; 32]).expect("bytes");
    w.u64(1);
    let payload = w.finish();

    let result = Ledger::decode(&payload);
    assert!(matches!(result, Err(LedgerError::Decode(DecodeError::UnknownClass { .. }))));
}

/// Ledger::decode refuses newer version.
#[test]
fn ledger_decode_refuses_newer_version() {
    let mut w = Writer::new(ClassId::StrategyRunRecorded, crate::runs::ledger::VERSION + 1);
    w.bytes(&[0u8; 32]).expect("bytes");
    let payload = w.finish();

    let result = Ledger::decode(&payload);
    assert!(matches!(result, Err(LedgerError::Decode(DecodeError::UnsupportedVersion { .. }))));
}

/// Ledger::of returns entries by specification.
#[test]
fn ledger_of_returns_entries_by_specification() {
    let mut ledger = Ledger::default();
    let spec1 = Digest([1u8; 32]);
    let spec2 = Digest([2u8; 32]);

    ledger
        .apply(&LedgerEvent::Ran(RunLedgerEntry {
            specification: spec1,
            class: "research".to_string(),
            started_ns: 1,
            ended_ns: 2,
            exit: ExitReason::Completed { status: 0 },
            emitted: Digest([9u8; 32]),
            strategy: None,
            program: None,
            content: None,
        }))
        .expect("apply");

    ledger
        .apply(&LedgerEvent::Ran(RunLedgerEntry {
            specification: spec2,
            class: "observer".to_string(),
            started_ns: 1,
            ended_ns: 2,
            exit: ExitReason::Completed { status: 0 },
            emitted: Digest([9u8; 32]),
            strategy: None,
            program: None,
            content: None,
        }))
        .expect("apply");

    let runs1 = ledger.of(&spec1);
    assert_eq!(runs1.len(), 1);
    assert_eq!(runs1[0].class, "research");

    let runs2 = ledger.of(&spec2);
    assert_eq!(runs2.len(), 1);
    assert_eq!(runs2[0].class, "observer");

    let runs3 = ledger.of(&Digest([3u8; 32]));
    assert!(runs3.is_empty());
}

/// Ledger::identities returns all recorded specifications.
#[test]
fn ledger_identities_returns_specifications() {
    let mut ledger = Ledger::default();
    let spec1 = Digest([1u8; 32]);
    let spec2 = Digest([2u8; 32]);

    ledger
        .apply(&LedgerEvent::Ran(RunLedgerEntry {
            specification: spec1,
            class: "research".to_string(),
            started_ns: 1,
            ended_ns: 2,
            exit: ExitReason::Completed { status: 0 },
            emitted: Digest([9u8; 32]),
            strategy: None,
            program: None,
            content: None,
        }))
        .expect("apply");

    ledger
        .apply(&LedgerEvent::Ran(RunLedgerEntry {
            specification: spec2,
            class: "observer".to_string(),
            started_ns: 1,
            ended_ns: 2,
            exit: ExitReason::Completed { status: 0 },
            emitted: Digest([9u8; 32]),
            strategy: None,
            program: None,
            content: None,
        }))
        .expect("apply");

    let ids = ledger.identities();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&spec1));
    assert!(ids.contains(&spec2));
}

/// Ledger::of_strategy returns runs by strategy digest.
#[test]
fn ledger_of_strategy_returns_runs_by_strategy() {
    let mut ledger = Ledger::default();
    let strat = Digest([1u8; 32]);
    let spec1 = Digest([2u8; 32]);
    let spec2 = Digest([3u8; 32]);

    ledger
        .apply(&LedgerEvent::Ran(RunLedgerEntry {
            specification: spec1,
            class: "research".to_string(),
            started_ns: 1,
            ended_ns: 2,
            exit: ExitReason::Completed { status: 0 },
            emitted: Digest([9u8; 32]),
            strategy: Some(strat),
            program: None,
            content: None,
        }))
        .expect("apply");

    ledger
        .apply(&LedgerEvent::Ran(RunLedgerEntry {
            specification: spec2,
            class: "observer".to_string(),
            started_ns: 1,
            ended_ns: 2,
            exit: ExitReason::Completed { status: 0 },
            emitted: Digest([9u8; 32]),
            strategy: Some(strat),
            program: None,
            content: None,
        }))
        .expect("apply");

    let found = ledger.of_strategy(&strat);
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|(_, c)| c == "research" || c == "observer"));
}

/// Ledger::of_strategy returns empty for unknown strategy.
#[test]
fn ledger_of_strategy_returns_empty_for_unknown() {
    let ledger = Ledger::default();
    let found = ledger.of_strategy(&Digest([99u8; 32]));
    assert!(found.is_empty());
}

/// Ledger::admissions_of returns admissions for a specification.
#[test]
fn ledger_admissions_of_returns_admissions() {
    let mut ledger = Ledger::default();
    let spec = Digest([1u8; 32]);

    let admitted1 = Admitted {
        specification: spec,
        from: 1,
        through: 2,
        count: 2,
        proposals: "proposals".to_string(),
        market: "market-venue-a".to_string(),
        market_through: 50,
    };
    let admitted2 = Admitted {
        specification: spec,
        from: 3,
        through: 5,
        count: 3,
        proposals: "proposals".to_string(),
        market: "market-venue-a".to_string(),
        market_through: 100,
    };

    ledger.apply(&LedgerEvent::Admitted(admitted1)).expect("apply");
    ledger.apply(&LedgerEvent::Admitted(admitted2)).expect("apply");

    let admissions = ledger.admissions_of(&spec);
    assert_eq!(admissions.len(), 2);
    assert_eq!(admissions[0].from, 1);
    assert_eq!(admissions[1].from, 3);
}

/// Ledger::admissions_of returns empty for no admissions.
#[test]
fn ledger_admissions_of_returns_empty_for_none() {
    let ledger = Ledger::default();
    let admissions = ledger.admissions_of(&Digest([1u8; 32]));
    assert!(admissions.is_empty());
}

/// LedgerError::Display renders each variant.
#[test]
fn ledger_error_display_renders_each_variant() {
    use bijective_event_store::store::StoreError;
    use bijective_serialization::codec::DecodeError;
    use bijective_serialization::codec::writer::EncodeError;
    use std::io;

    let err = LedgerError::Encode(EncodeError::FieldTooLong { len: 999 });
    assert!(err.to_string().contains("could not be encoded"));

    let err = LedgerError::Store(StoreError::Io(io::Error::other("test")));
    assert!(err.to_string().contains("could not be recorded"));

    let err = LedgerError::Decode(DecodeError::Truncated { wanted: 10, remaining: 5 });
    assert!(err.to_string().contains("could not be read"));
}

/// LedgerEvent preserves order of Ran and Admitted events.
#[test]
fn ledger_event_order_preserved() {
    let mut ledger = Ledger::default();
    let spec = Digest([1u8; 32]);

    let entry1 = RunLedgerEntry {
        specification: spec,
        class: "research".to_string(),
        started_ns: 1,
        ended_ns: 2,
        exit: ExitReason::Completed { status: 0 },
        emitted: Digest([9u8; 32]),
        strategy: None,
        program: None,
        content: None,
    };
    ledger.apply(&LedgerEvent::Ran(entry1.clone())).expect("apply");

    let admitted = Admitted {
        specification: spec,
        from: 1,
        through: 1,
        count: 1,
        proposals: "proposals".to_string(),
        market: "market-venue-a".to_string(),
        market_through: 10,
    };
    ledger.apply(&LedgerEvent::Admitted(admitted.clone())).expect("apply");

    let entry2 = RunLedgerEntry {
        specification: spec,
        class: "research".to_string(),
        started_ns: 3,
        ended_ns: 4,
        exit: ExitReason::Timeout,
        emitted: Digest([9u8; 32]),
        strategy: None,
        program: None,
        content: None,
    };
    ledger.apply(&LedgerEvent::Ran(entry2.clone())).expect("apply");

    let runs = ledger.of(&spec);
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].exit, ExitReason::Completed { status: 0 });
    assert_eq!(runs[1].exit, ExitReason::Timeout);

    let admissions = ledger.admissions_of(&spec);
    assert_eq!(admissions.len(), 1);
}

/// Recorded::at returns the landed position.
#[test]
fn recorded_at_returns_position() {
    let recorded = Recorded { landed: 42 };
    assert_eq!(recorded.at(), 42);
}

/// LedgerEvent::Ran and ::Admitted are distinct types.
#[test]
fn ledger_event_variants_are_distinct() {
    let entry = RunLedgerEntry {
        specification: Digest([1u8; 32]),
        class: "research".to_string(),
        started_ns: 1,
        ended_ns: 2,
        exit: ExitReason::Completed { status: 0 },
        emitted: Digest([9u8; 32]),
        strategy: None,
        program: None,
        content: None,
    };
    let admitted = Admitted {
        specification: Digest([1u8; 32]),
        from: 1,
        through: 1,
        count: 1,
        proposals: "proposals".to_string(),
        market: "market-venue-a".to_string(),
        market_through: 10,
    };

    let ran = LedgerEvent::Ran(entry);
    let admitted_event = LedgerEvent::Admitted(admitted);

    assert!(matches!(ran, LedgerEvent::Ran(_)));
    assert!(matches!(admitted_event, LedgerEvent::Admitted(_)));
    assert!(!matches!(ran, LedgerEvent::Admitted(_)));
    assert!(!matches!(admitted_event, LedgerEvent::Ran(_)));
}
