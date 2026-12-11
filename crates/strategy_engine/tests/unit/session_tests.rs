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

//! Unit tests for the session module.

use super::*;
use crate::session::{
    SentThrough, SessionMark, VERSION, decode as decode_mark, encode as encode_mark,
};
use bijective_event_store::digest::Digest;
use bijective_event_store::projection::Projection;
use bijective_serialization::codec::{ClassId, DecodeError, Writer};

fn digest_of(byte: u8) -> Digest {
    Digest([byte; 32])
}

/// SessionMark encode/decode round-trip for version 2 (with market_stream).
#[test]
fn session_mark_v2_round_trip() {
    let mark = SessionMark {
        strategy: digest_of(7),
        market_stream: Some("market-venue-a".into()),
        sent_through: 4_102,
        at_ns: 1_788_000_000_000_000_000,
    };

    let payload = encode_mark(&mark).expect("encode");
    let read = decode_mark(&payload).expect("decode");

    assert_eq!(read, mark);
}

/// SessionMark encode/decode round-trip for version 1 (without market_stream).
#[test]
fn session_mark_v1_round_trip() {
    let mut w = Writer::new(ClassId::StrategySessionMark, 1);
    w.bytes(&[7u8; 32]).expect("bytes");
    w.u64(4_102);
    w.i128(1_788_000_000_000_000_000);

    let payload = w.finish();
    let read = decode_mark(&payload).expect("decode v1");

    assert_eq!(read.strategy, digest_of(7));
    assert_eq!(read.market_stream, None);
    assert_eq!(read.sent_through, 4_102);
    assert_eq!(read.at_ns, 1_788_000_000_000_000_000);
}

/// A newer version is refused rather than read as a shorter one.
#[test]
fn session_mark_newer_version_is_refused() {
    let mut w = Writer::new(ClassId::StrategySessionMark, VERSION + 1);
    w.bytes(&[0u8; 32]).expect("bytes");
    w.u64(1);
    w.i128(1);

    let read = decode_mark(&w.finish());
    assert!(read.is_err(), "a version this build does not know must be refused");
}

/// An unknown class is refused.
#[test]
fn session_mark_unknown_class_is_refused() {
    let mut payload = Vec::new();
    payload.extend_from_slice(&9999u16.to_be_bytes()); // unknown class
    payload.extend_from_slice(&VERSION.to_be_bytes()); // version 2
    payload.extend_from_slice(&(32u32).to_be_bytes()); // strategy length
    payload.extend_from_slice(&[0u8; 32]); // strategy bytes
    payload.push(0); // no market stream (version 1 style)
    payload.extend_from_slice(&1u64.to_be_bytes()); // sent_through
    payload.extend_from_slice(&1i128.to_be_bytes()); // at_ns

    let read = decode_mark(&payload);
    assert!(read.is_err(), "an unknown class must be refused");
}

/// SentThrough stores the furthest position per strategy and stream.
#[test]
fn sent_through_stores_furthest_per_strategy_and_stream() {
    let mut sent = SentThrough::default();
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 100,
        at_ns: 1,
    })
    .expect("apply");
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 200,
        at_ns: 2,
    })
    .expect("apply");

    // Should keep the furthest (200), not the latest (also 200 in this case)
    assert_eq!(sent.of(&digest_of(1), "market-a", true), Some(200));
}

/// A backwards mark does not move the furthest position backwards.
#[test]
fn sent_through_ignores_backwards_mark() {
    let mut sent = SentThrough::default();
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 500,
        at_ns: 1,
    })
    .expect("apply");
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 100,
        at_ns: 2,
    })
    .expect("apply");

    // Should keep 500, not go back to 100
    assert_eq!(sent.of(&digest_of(1), "market-a", true), Some(500));
}

/// Different streams for the same strategy keep separate positions.
#[test]
fn sent_through_separates_streams() {
    let mut sent = SentThrough::default();
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 100,
        at_ns: 1,
    })
    .expect("apply");
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-b".into()),
        sent_through: 200,
        at_ns: 2,
    })
    .expect("apply");

    assert_eq!(sent.of(&digest_of(1), "market-a", false), Some(100));
    assert_eq!(sent.of(&digest_of(1), "market-b", false), Some(200));
}

/// A version 1 mark (no stream) serves a single-stream session but not multi-stream.
#[test]
fn sent_through_v1_mark_serves_single_stream_only() {
    let mut sent = SentThrough::default();
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 100,
        at_ns: 1,
    })
    .expect("apply");

    // Version 1 mark (no stream)
    let mut w = Writer::new(ClassId::StrategySessionMark, 1);
    w.bytes(&[1u8; 32]).expect("bytes");
    w.u64(900);
    w.i128(2);
    let v1 = decode_mark(&w.finish()).expect("decode v1");
    assert_eq!(v1.market_stream, None);
    sent.apply(&v1).expect("apply v1");

    // Single-stream session (only_stream=true) takes the v1 mark for market-b
    assert_eq!(sent.of(&digest_of(1), "market-b", true), Some(900));
    // Multi-stream session (only_stream=false) does not
    assert_eq!(sent.of(&digest_of(1), "market-b", false), None);
}

/// Different strategies keep separate progress.
#[test]
fn sent_through_separates_strategies() {
    let mut sent = SentThrough::default();
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 100,
        at_ns: 1,
    })
    .expect("apply");
    sent.apply(&SessionMark {
        strategy: digest_of(2),
        market_stream: Some("market-a".into()),
        sent_through: 200,
        at_ns: 2,
    })
    .expect("apply");

    assert_eq!(sent.of(&digest_of(1), "market-a", false), Some(100));
    assert_eq!(sent.of(&digest_of(2), "market-a", false), Some(200));
}

/// A strategy with no mark returns None.
#[test]
fn sent_through_returns_none_for_unknown_strategy() {
    let mut sent = SentThrough::default();
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 100,
        at_ns: 1,
    })
    .expect("apply");

    assert_eq!(sent.of(&digest_of(99), "market-a", true), None);
}

/// The furthest, not the last: a mark that could move backwards would understate a gap.
#[test]
fn progress_is_furthest_not_latest() {
    let mut sent = SentThrough::default();
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 900,
        at_ns: 2,
    })
    .expect("apply");
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 100,
        at_ns: 3,
    })
    .expect("apply");

    assert_eq!(sent.of(&digest_of(1), "market-a", true), Some(900));
}

/// SessionMark decode with invalid strategy length returns error.
#[test]
fn session_mark_decode_invalid_strategy_length() {
    let mut w = Writer::new(ClassId::StrategySessionMark, VERSION);
    w.bytes(&[7u8; 31]).expect("bytes"); // wrong length
    w.u8(0); // no market stream
    w.u64(1);
    w.i128(1);

    let read = decode_mark(&w.finish());
    assert!(matches!(read, Err(DecodeError::InvalidValue { field, .. }) if field == "strategy"));
}

/// SessionMark decode with invalid stream marker returns error.
#[test]
fn session_mark_decode_invalid_stream_marker() {
    let mut w = Writer::new(ClassId::StrategySessionMark, VERSION);
    w.bytes(&[7u8; 32]).expect("bytes");
    w.u8(2); // invalid marker (should be 0 or 1)
    w.u64(1);
    w.i128(1);

    let read = decode_mark(&w.finish());
    assert!(matches!(read, Err(DecodeError::InvalidValue { field, .. }) if field == "stream"));
}

/// SentThrough::of with only_stream=true returns unnamed mark for unknown stream.
#[test]
fn sent_through_only_stream_returns_unnamed_for_unknown_stream() {
    let mut sent = SentThrough::default();
    // Apply v1 mark (no stream)
    let mut w = Writer::new(ClassId::StrategySessionMark, 1);
    w.bytes(&[1u8; 32]).expect("bytes");
    w.u64(900);
    w.i128(2);
    let v1 = decode_mark(&w.finish()).expect("decode v1");
    sent.apply(&v1).expect("apply");

    // Single-stream session takes the v1 mark for any stream
    assert_eq!(sent.of(&digest_of(1), "any-stream", true), Some(900));
}

/// SentThrough::of with only_stream=false returns None for unknown stream.
#[test]
fn sent_through_multi_stream_returns_none_for_unknown_stream() {
    let mut sent = SentThrough::default();
    sent.apply(&SessionMark {
        strategy: digest_of(1),
        market_stream: Some("market-a".into()),
        sent_through: 100,
        at_ns: 1,
    })
    .expect("apply");

    // Multi-stream session does not take unnamed mark for unknown stream
    assert_eq!(sent.of(&digest_of(1), "unknown-stream", false), None);
}

/// SentThrough::of returns None for unknown strategy even with only_stream=true.
#[test]
fn sent_through_unknown_strategy_returns_none_even_for_single_stream() {
    let mut sent = SentThrough::default();
    let mut w = Writer::new(ClassId::StrategySessionMark, 1);
    w.bytes(&[1u8; 32]).expect("bytes");
    w.u64(900);
    w.i128(2);
    let v1 = decode_mark(&w.finish()).expect("decode v1");
    sent.apply(&v1).expect("apply");

    assert_eq!(sent.of(&digest_of(99), "any-stream", true), None);
}
