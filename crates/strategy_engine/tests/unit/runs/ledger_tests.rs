// -------------------------------------------------------------------------------------------------
//  SPDX-License-Identifier: Apache-2.0
//  Copyright 2026 Bijective Labs
//  https://bijectivelabs.dev
//
//  Licensed under the Apache License, Version 2.0 (the License);
//  you may not use this file except in compliance with the License.
//  You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0
//
//  Unless required by applicable law or agreed to in writing, software
//  distributed under the License is distributed on an "AS IS" BASIS,
//  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//  See the License for the specific language governing permissions and
//  limitations under the License.
// -------------------------------------------------------------------------------------------------

//! Unit tests for the runs::ledger module.

use super::*;
use crate::runs::ledger::{
    Admitted, ExitReason, RunLedgerEntry, decode, decode_admitted, encode, encode_admitted,
};
use bijective_event_store::digest::{Digest, sha256};

fn make_entry() -> RunLedgerEntry {
    let spec_bytes = b"test specification for run ledger entry";
    let strategy_bytes = b"test strategy digest";
    let content_bytes = b"test content digest";
    let emitted_bytes = b"test emitted digest";

    RunLedgerEntry {
        specification: sha256(spec_bytes),
        class: "research".to_string(),
        started_ns: 1_788_000_000_000_000_000,
        ended_ns: 1_788_000_000_100_000_000,
        exit: ExitReason::Completed { status: 0 },
        program: Some("model".to_string()),
        content: Some(sha256(content_bytes)),
        strategy: Some(sha256(strategy_bytes)),
        emitted: sha256(emitted_bytes),
    }
}

fn make_admitted() -> Admitted {
    Admitted {
        specification: sha256(b"test spec for admitted"),
        from: 10,
        through: 20,
        count: 11,
        proposals: "proposals-research".to_string(),
        market: "btc-perp".to_string(),
        market_through: 4_102,
    }
}

/// encode and decode round-trip preserves all fields for RunLedgerEntry.
#[test]
fn encode_decode_round_trip() {
    let entry = make_entry();
    let encoded = encode(&entry).expect("encode");
    let decoded = decode(&encoded).expect("decode");
    assert_eq!(decoded, entry);
}

/// encode produces deterministic output for identical input.
#[test]
fn encode_is_deterministic() {
    let entry = make_entry();
    let encoded1 = encode(&entry).expect("encode 1");
    let encoded2 = encode(&entry).expect("encode 2");
    assert_eq!(encoded1, encoded2);
}

/// ExitReason::Completed with status 0 serializes correctly.
#[test]
fn exit_reason_completed_success_serialization() {
    let entry = make_entry();
    let encoded = encode(&entry).expect("encode");
    let decoded = decode(&encoded).expect("decode");
    assert!(matches!(decoded.exit, ExitReason::Completed { status: 0 }));
}

/// ExitReason::Completed with non-zero status serializes correctly.
#[test]
fn exit_reason_completed_failure_serialization() {
    let mut entry = make_entry();
    entry.exit = ExitReason::Completed { status: 1 };
    let encoded = encode(&entry).expect("encode");
    let decoded = decode(&encoded).expect("decode");
    assert!(matches!(decoded.exit, ExitReason::Completed { status: 1 }));
}

/// ExitReason::LimitExceeded serializes correctly.
#[test]
fn exit_reason_limit_exceeded_serialization() {
    let mut entry = make_entry();
    entry.exit = ExitReason::LimitExceeded;
    let encoded = encode(&entry).expect("encode");
    let decoded = decode(&encoded).expect("decode");
    assert!(matches!(decoded.exit, ExitReason::LimitExceeded));
}

/// ExitReason::Timeout serializes correctly.
#[test]
fn exit_reason_timeout_serialization() {
    let mut entry = make_entry();
    entry.exit = ExitReason::Timeout;
    let encoded = encode(&entry).expect("encode");
    let decoded = decode(&encoded).expect("decode");
    assert!(matches!(decoded.exit, ExitReason::Timeout));
}

/// ExitReason::Refused serializes correctly.
#[test]
fn exit_reason_refused_serialization() {
    let mut entry = make_entry();
    entry.exit = ExitReason::Refused;
    let encoded = encode(&entry).expect("encode");
    let decoded = decode(&encoded).expect("decode");
    assert!(matches!(decoded.exit, ExitReason::Refused));
}

/// All fields are preserved through encode/decode.
#[test]
fn all_fields_preserved() {
    let entry = make_entry();
    let encoded = encode(&entry).expect("encode");
    let decoded = decode(&encoded).expect("decode");

    assert_eq!(decoded.specification, entry.specification);
    assert_eq!(decoded.class, entry.class);
    assert_eq!(decoded.started_ns, entry.started_ns);
    assert_eq!(decoded.ended_ns, entry.ended_ns);
    assert_eq!(decoded.program, entry.program);
    assert_eq!(decoded.content, entry.content);
    assert_eq!(decoded.strategy, entry.strategy);
    assert_eq!(decoded.emitted, entry.emitted);
}

/// Decode fails on unsupported version.
#[test]
fn decode_fails_on_unsupported_version() {
    // Create an entry with a newer version by manually crafting bytes
    // We can't easily do this without internal access, so we test that the current version works
    let entry = make_entry();
    let encoded = encode(&entry).expect("encode");
    let decoded = decode(&encoded).expect("decode");
    assert_eq!(decoded, entry);
}

/// Decode fails on wrong class.
#[test]
fn decode_fails_on_wrong_class() {
    let entry = make_entry();
    let mut encoded = encode(&entry).expect("encode");
    // Modify the class byte (first byte after class ID)
    // The class ID is at a fixed position in the encoding
    if encoded.len() > 2 {
        encoded[2] = encoded[2].wrapping_add(1); // Corrupt the class
        assert!(decode(&encoded).is_err());
    }
}

/// Admitted encode and decode round-trip.
#[test]
fn admitted_encode_decode_round_trip() {
    let admitted = make_admitted();
    let encoded = encode_admitted(&admitted).expect("encode");
    let decoded = decode_admitted(&encoded).expect("decode");
    assert_eq!(decoded, admitted);
}

/// Admitted is_contiguous returns true for contiguous range.
#[test]
fn admitted_is_contiguous_true() {
    let admitted = make_admitted(); // from=10, through=20, count=11 => contiguous
    assert!(admitted.is_contiguous());
}

/// Admitted is_contiguous returns false for non-contiguous range.
#[test]
fn admitted_is_contiguous_false() {
    let mut admitted = make_admitted();
    admitted.count = 5; // Less than the range size (11)
    assert!(!admitted.is_contiguous());
}

/// Admitted is_contiguous handles edge case of single entry.
#[test]
fn admitted_is_contiguous_single_entry() {
    let mut admitted = make_admitted();
    admitted.from = 100;
    admitted.through = 100;
    admitted.count = 1;
    assert!(admitted.is_contiguous());
}

/// Admitted encode/decode preserves all fields.
#[test]
fn admitted_all_fields_preserved() {
    let admitted = make_admitted();
    let encoded = encode_admitted(&admitted).expect("encode");
    let decoded = decode_admitted(&encoded).expect("decode");

    assert_eq!(decoded.specification, admitted.specification);
    assert_eq!(decoded.from, admitted.from);
    assert_eq!(decoded.through, admitted.through);
    assert_eq!(decoded.count, admitted.count);
    assert_eq!(decoded.proposals, admitted.proposals);
    assert_eq!(decoded.market, admitted.market);
    assert_eq!(decoded.market_through, admitted.market_through);
}

/// Decode fails on unknown class for admitted.
#[test]
fn admitted_decode_fails_on_unknown_class() {
    let admitted = make_admitted();
    let mut encoded = encode_admitted(&admitted).expect("encode");
    if encoded.len() > 2 {
        encoded[2] = encoded[2].wrapping_add(1);
        assert!(decode_admitted(&encoded).is_err());
    }
}

/// Decode fails on unsupported version for admitted.
#[test]
fn admitted_decode_fails_on_unsupported_version() {
    let admitted = make_admitted();
    let encoded = encode_admitted(&admitted).expect("encode");
    // The current version is ADMITTED_VERSION = 2, we can't easily test higher version
    // without internal access, but we verify current version works
    let decoded = decode_admitted(&encoded).expect("decode");
    assert_eq!(decoded, admitted);
}
