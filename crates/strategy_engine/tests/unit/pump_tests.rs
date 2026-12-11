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

//!
use super::*;
use crate::protocol::{Batch, DecidedAt, Sent};
use crate::pump::{
    Admitting, Fed, PumpError, Refused, admit_lines, admit_result, is_facts, market, opening,
    read_fed, read_fed_after, since, window,
};
use bijective_event_store::store::StreamWriter;
use bijective_model::{InstrumentId, Sequence};
use bijective_serialization::codec::{DecodeError, writer::EncodeError};
use bijective_serialization::signal::fees::FeesError;
use bijective_serialization::signal::instruments::InstrumentsError;
use bijective_serialization::signal::market::BookUpdate;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("bijective-pump-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn book_update(price: i128) -> BookUpdate {
    BookUpdate {
        instrument: InstrumentId::new("btc-perp"),
        seq: Sequence::Numbered(1),
        venue_ts_ms: 1_788_000_000_000,
        received_at_ns: None,
        bid_price: price,
        bid_quantity: 1_500,
        ask_price: price + 125,
        ask_quantity: 900,
        bid_depth: 5,
        ask_depth: 5,
    }
}

fn proposal_line(price: Option<&str>, cap: Option<&str>) -> String {
    let mut fields = vec![
        r#""emit":"proposal""#.to_string(),
        r#""desk":"alpha""#.to_string(),
        r#""instrument":"btc-perp""#.to_string(),
        r#""side":"buy""#.to_string(),
        r#""quantity_scaled":"1500""#.to_string(),
        r#""client_id":"abc123""#.to_string(),
        r#""decided_at_ns":"1788000000000000000""#.to_string(),
    ];
    if let Some(p) = price {
        fields.push(format!(r#""price_scaled":"{p}""#));
    }
    if let Some(c) = cap {
        fields.push(format!(r#""cap_scaled":"{c}""#));
    }
    format!("{{{}}}", fields.join(","))
}

fn sent() -> Sent {
    Sent::from(Batch::of(0, 10))
}

fn admitting<'a>(sent: &'a Sent, placeable: bool, strategy: Option<&'a str>) -> Admitting<'a> {
    Admitting { sent, placeable, strategy }
}

/// opening returns None for a stream with no venue.
#[test]
fn pump_opening_returns_none_for_no_venue() {
    let dir = temp_dir("opening-none");
    let result = opening(&dir, "unknown-stream").expect("opening");
    assert!(result.is_none());
    let _ = fs::remove_dir_all(&dir);
}

/// opening returns venue, fees, and instruments when declared.
#[test]
fn pump_opening_returns_venue_fees_and_instruments() {
    use bijective_event_store::store::StreamWriter;
    use bijective_serialization::signal::fees::{FEES, Fees, encode as encode_fees};
    use bijective_serialization::signal::instruments::{
        InstrumentRules, VenueInstruments, encode as encode_instr, stream_for,
    };

    let dir = temp_dir("opening-full");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("store");

    // No fees, no instruments -> returns venue line with empty fees/instruments
    let line = opening(&dir, "market-venue-a").expect("read").expect("a line");
    let text = String::from_utf8(line).expect("utf-8");
    assert!(text.contains(r#""event":"venue""#), "{text}");
    assert!(text.contains(r#""venue":"venue-a""#), "{text}");
    assert!(!text.contains(r#""taker_fee_bps_scaled""#), "{text}");
    assert!(!text.contains(r#""maker_fee_bps_scaled""#), "{text}");
    assert!(!text.contains(r#""instruments""#), "{text}");

    // Declare fees
    let declared = Fees {
        venue: "venue-a".into(),
        taker: 550_000_000,
        maker: -100_000_000,
        source: "venue fee page".into(),
        read_at_ns: 1,
    };
    let mut w = StreamWriter::open(&dir, FEES).expect("open");
    w.append(&encode_fees(&declared).expect("encode")).expect("append");

    // Declare instruments
    let declared_instr = VenueInstruments {
        venue: "venue-a".into(),
        instruments: vec![InstrumentRules {
            instrument: "btc-perp".into(),
            price_scale: 1,
            quantity_scale: 3,
            price_tick: 5,
            quantity_lot: 1,
            minimum_size: 1,
            minimum_notional: 50,
            trading: true,
            kind: Some("perpetual".into()),
            quote_currency: Some("usdt".into()),
            settlement_currency: Some("usdt".into()),
            base_currency: None,
        }],
    };
    let mut w = StreamWriter::open(&dir, &stream_for("venue-a")).expect("open");
    w.append(&encode_instr(&declared_instr).expect("encode")).expect("append");

    let line = opening(&dir, "market-venue-a").expect("read").expect("a line");
    let text = String::from_utf8(line).expect("utf-8");
    assert!(text.contains(r#""venue":"venue-a""#), "{text}");
    assert!(text.contains(r#""taker_fee_bps_scaled":"550000000""#), "{text}");
    assert!(text.contains(r#""maker_fee_bps_scaled":"-100000000""#), "{text}");
    assert!(text.contains(r#""instrument":"btc-perp""#), "{text}");
    assert!(text.contains(r#""kind":"perpetual""#), "{text}");

    let _ = fs::remove_dir_all(&dir);
}

/// window produces end_of_window line.
#[test]
fn pump_window_produces_end_of_window() {
    let updates = [(0u64, book_update(2_654_375))];
    let bytes = window(&updates, Some("venue-a")).expect("render");
    let text = String::from_utf8(bytes).expect("utf-8");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.last(), Some(&r#"{"event":"end_of_window"}"#));
}

/// window renders position and venue in each update.
#[test]
fn pump_window_renders_position_and_venue() {
    let updates = [(42u64, book_update(1))];
    let bytes = window(&updates, Some("venue-a")).expect("render");
    let text = String::from_utf8(bytes).expect("utf-8");
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].contains(r#""position":"42""#));
    assert!(lines[0].contains(r#""venue":"venue-a""#));
}

/// window with no venue renders without venue field.
#[test]
fn pump_window_without_venue_omits_venue_field() {
    let updates = [(0u64, book_update(1))];
    let bytes = window(&updates, None).expect("render");
    let text = String::from_utf8(bytes).expect("utf-8");
    assert!(!text.contains(r#""venue""#));
}

/// admit_lines admits valid proposals and refuses invalid ones.
#[test]
fn pump_admit_lines_admits_valid_and_refuses_invalid() {
    let dir = temp_dir("admit-lines");
    let mut writer = StreamWriter::open(&dir, "proposals").expect("writer");
    let sent = sent();
    let adm = admitting(&sent, true, Some("test-strat"));

    let lines =
        [proposal_line(Some("5000000000000"), None), "not a proposal".to_string(), String::new()];
    let (admitted, refused) =
        admit_lines(lines.iter().map(|s| s.as_str()), &adm, &mut writer).expect("admit_lines");
    assert_eq!(admitted.len(), 1);
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].line, 2);
    fs::remove_dir_all(&dir).ok();
}

/// admit_lines stamps strategy name on admitted proposals.
#[test]
fn pump_admit_lines_stamps_strategy_name() {
    let dir = temp_dir("admit-strategy");
    let mut writer = StreamWriter::open(&dir, "proposals").expect("writer");
    let sent = sent();
    let adm = admitting(&sent, true, Some("alpha-strat"));

    let out = format!("{}\n", proposal_line(Some("100"), None));
    let (admitted, refused) = admit_lines(out.lines(), &adm, &mut writer).expect("admit");
    assert_eq!(admitted.len(), 1);
    assert!(refused.is_empty());
    drop(writer);

    let written =
        bijective_event_store::store::read_range(&dir, "proposals", 0, u64::MAX).expect("range");
    let proposal = bijective_serialization::signal::decode(&written[0].payload).expect("decode");
    assert_eq!(proposal.strategy.as_deref(), Some("alpha-strat"));

    fs::remove_dir_all(&dir).ok();
}

/// admit_lines rejects proposals with unplaceable decisions when placeable is false.
#[test]
fn pump_admit_lines_rejects_unplaceable_when_not_placeable() {
    let dir = temp_dir("admit-unplaceable");
    let mut writer = StreamWriter::open(&dir, "proposals").expect("writer");
    let sent = Sent::from(Batch::of(0, 3));
    let adm = Admitting { sent: &sent, placeable: false, strategy: Some("test") };

    // Proposal with explicit decided_at_position should be refused when not placeable
    let proposal = proposal_line(Some("100"), None).replace("}", r#","decided_at_position":"1"}"#);
    let out = format!("{}\n", proposal);
    let (admitted, refused) = admit_lines(out.lines(), &adm, &mut writer).expect("admit");
    assert_eq!(admitted.len(), 0);
    assert_eq!(refused.len(), 1);
    assert!(matches!(refused[0].because, crate::protocol::LineError::DecisionUnplaceable));

    fs::remove_dir_all(&dir).ok();
}

/// admit_lines rejects proposals that claim decision outside sent batch.
#[test]
fn pump_admit_lines_rejects_out_of_batch() {
    let dir = temp_dir("admit-oob");
    let mut writer = StreamWriter::open(&dir, "proposals").expect("writer");
    let sent = sent();
    let adm = admitting(&sent, true, Some("test"));

    // Batch sent is 0-10, but proposal claims position 15
    let claiming = proposal_line(Some("100"), None).replace("}", r#","decided_at_position":"15"}"#);
    let (admitted, refused) = admit_lines(claiming.lines(), &adm, &mut writer).expect("admit");
    assert_eq!(admitted.len(), 0);
    assert_eq!(refused.len(), 1);

    fs::remove_dir_all(&dir).ok();
}

/// admit_lines accepts blank lines (buffered writer newline).
#[test]
fn pump_admit_lines_accepts_blank_line() {
    let dir = temp_dir("admit-blank");
    let mut writer = StreamWriter::open(&dir, "proposals").expect("writer");
    let sent = sent();
    let adm = admitting(&sent, true, Some("test"));

    let (admitted, refused) =
        admit_lines(format!("{}\n\n", proposal_line(Some("1"), None)).lines(), &adm, &mut writer)
            .expect("admit");
    assert_eq!(admitted.len(), 1);
    assert!(refused.is_empty());

    fs::remove_dir_all(&dir).ok();
}

/// Fed::arrival uses received_at_ns when available.
#[test]
fn pump_fed_arrival_uses_received_when_available() {
    let top = BookUpdate {
        instrument: InstrumentId::new("btc-perp"),
        seq: Sequence::Numbered(1),
        venue_ts_ms: 1_000,
        received_at_ns: Some(2_000_000_000),
        bid_price: 1,
        bid_quantity: 1,
        ask_price: 2,
        ask_quantity: 1,
        bid_depth: 1,
        ask_depth: 1,
    };
    let fed = Fed::Book(top);
    assert_eq!(fed.arrival(), 2_000_000_000);
}

/// Fed::arrival falls back to venue_ts_ms * 1_000_000 when received_at_ns absent.
#[test]
fn pump_fed_arrival_falls_back_to_venue_ts() {
    let top = BookUpdate {
        instrument: InstrumentId::new("btc-perp"),
        seq: Sequence::Numbered(1),
        venue_ts_ms: 1_500,
        received_at_ns: None,
        bid_price: 1,
        bid_quantity: 1,
        ask_price: 2,
        ask_quantity: 1,
        bid_depth: 1,
        ask_depth: 1,
    };
    let fed = Fed::Book(top);
    assert_eq!(fed.arrival(), 1_500_000_000);
}

/// Fed::line for Book renders position and venue.
#[test]
fn pump_fed_book_line_renders_position_and_venue() {
    let top = BookUpdate {
        instrument: InstrumentId::new("btc-perp"),
        seq: Sequence::Numbered(7),
        venue_ts_ms: 1_788_000_000_000,
        received_at_ns: Some(1_788_000_000_001_000_000),
        bid_price: 2_654_375,
        bid_quantity: 1_500,
        ask_price: 2_654_500,
        ask_quantity: 900,
        bid_depth: 5,
        ask_depth: 5,
    };
    let fed = Fed::Book(top);
    let line = fed.line(42, Some("venue-a")).expect("render");
    assert!(line.contains(r#""position":"42""#));
    assert!(line.contains(r#""venue":"venue-a""#));
    assert!(line.contains(r#""bid_price":"2654375""#));
}

/// Fed::line for Fact renders position, kind, venue, and aggressor.
#[test]
fn pump_fed_fact_line_renders_position_kind_venue_aggressor() {
    use bijective_model::InstrumentId;
    use bijective_model::market::{Aggressor, ExchangeTime, MarketFact, Trade};
    use bijective_serialization::signal::facts::FactUpdate;

    let fact = FactUpdate {
        instrument: InstrumentId::new("btc-perp"),
        exchange_time: ExchangeTime::At { at_ns: 1_788_000_000_000_000_000 },
        received_at_ns: 1_788_000_000_001_000_000,
        fact: MarketFact::Trade(Trade {
            trade_id: "t-1".into(),
            aggressor: Aggressor::Buyer,
            price_scaled: 2_654_375,
            quantity_scaled: 1_500,
        }),
    };
    let fed = Fed::Fact(fact);
    let line = fed.line(100, Some("venue-a")).expect("render");
    assert!(line.contains(r#""fact_position":"100""#));
    assert!(line.contains(r#""kind":"trade""#));
    assert!(line.contains(r#""venue":"venue-a""#));
    assert!(line.contains(r#""aggressor":"buyer""#));
}

/// is_facts identifies facts streams correctly.
#[test]
fn pump_is_facts_identifies_facts_streams() {
    assert!(is_facts("facts-venue-a"));
    assert!(!is_facts("market-venue-a"));
    assert!(!is_facts("other-stream"));
}

/// PumpError::Display renders each variant.
#[test]
fn pump_error_display_renders_each_variant() {
    use bijective_event_store::store::StoreError;
    use bijective_serialization::codec::writer::EncodeError;
    use bijective_serialization::signal::fees::FeesError;
    use bijective_serialization::signal::instruments::InstrumentsError;
    use serde_json::Error as JsonError;

    let err = PumpError::Render(JsonError::io(std::io::Error::other("test")));
    assert!(err.to_string().contains("could not be rendered"));

    let err = PumpError::Undecodable { at: 42 };
    assert_eq!(err.to_string(), "the market entry at position 42 could not be read");

    let err = PumpError::Store(StoreError::Io(std::io::Error::other("test")));
    assert!(err.to_string().contains("store:"));

    let err = PumpError::Encode(EncodeError::FieldTooLong { len: 999 });
    assert!(err.to_string().contains("could not be encoded"));

    let err = PumpError::Fees(FeesError::NoSource);
    assert!(err.to_string().contains("fees could not be read"));

    let err = PumpError::Instruments(InstrumentsError::Decode(DecodeError::Truncated {
        wanted: 10,
        remaining: 5,
    }));
    assert!(err.to_string().contains("instrument rules could not be read"));
}

/// Admitting struct holds sent, placeable, and strategy.
#[test]
fn pump_admitting_holds_sent_placeable_strategy() {
    let sent = Sent::from(Batch::of(0, 10));
    let adm = Admitting { sent: &sent, placeable: true, strategy: Some("test-strat") };
    assert!(adm.placeable);
    assert_eq!(adm.strategy, Some("test-strat"));
}

/// Refused struct holds line number and reason.
#[test]
fn pump_refused_holds_line_and_reason() {
    use crate::protocol::LineError;
    let refused = Refused { line: 5, because: LineError::MarketOrderWithoutCap };
    assert_eq!(refused.line, 5);
    assert!(matches!(refused.because, LineError::MarketOrderWithoutCap));
}
