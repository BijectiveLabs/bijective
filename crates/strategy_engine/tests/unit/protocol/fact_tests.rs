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

//! Unit tests for the protocol::fact module.

use super::*;
use crate::protocol::Inbound;
use crate::protocol::fact::{FactValues, fact_line, open_interest, values_of};
use bijective_model::market::{
    Aggressor, ExchangeTime, Funding, Liquidation, LongShortRatio, MarketFact, OpenInterest,
    ScaledDecimal, Trade,
};
use bijective_model::{InstrumentId, Side};
use bijective_serialization::signal::facts::FactUpdate;

fn make_update(fact: MarketFact, exchange_time: ExchangeTime, received_at_ns: i128) -> FactUpdate {
    FactUpdate { instrument: InstrumentId::new("btc-perp"), exchange_time, received_at_ns, fact }
}

/// fact_line returns None for book snapshots and deltas (not facts).
#[test]
fn fact_line_returns_none_for_book_events() {
    use bijective_model::market::{BookDelta, BookLevel, BookSnapshot};

    let snapshot = make_update(
        MarketFact::BookSnapshot(BookSnapshot {
            sequence: bijective_model::Sequence::Numbered(1),
            bids: vec![BookLevel { price_scaled: 100, quantity_scaled: 10 }],
            asks: vec![BookLevel { price_scaled: 101, quantity_scaled: 10 }],
        }),
        ExchangeTime::At { at_ns: 1 },
        2,
    );
    assert!(crate::protocol::fact::fact_line(1, &snapshot, Some("venue-a")).is_none());

    let delta = make_update(
        MarketFact::BookDelta(BookDelta {
            sequence: bijective_model::Sequence::NotNumbered,
            changes: vec![],
        }),
        ExchangeTime::NotPublished,
        2,
    );
    assert!(crate::protocol::fact::fact_line(1, &delta, Some("venue-a")).is_none());
}

/// fact_line renders a trade with all fields as text.
#[test]
fn fact_line_renders_trade_with_all_fields() {
    let update = make_update(
        MarketFact::Trade(Trade {
            trade_id: "t-1".into(),
            aggressor: Aggressor::Buyer,
            price_scaled: 2_654_375,
            quantity_scaled: 1_500,
        }),
        ExchangeTime::At { at_ns: 1_788_000_000_000_000_000 },
        1_788_000_000_001_000_000,
    );
    let event =
        crate::protocol::fact::fact_line(42, &update, Some("venue-a")).expect("trade is a fact");
    let line = crate::protocol::to_line(&event).expect("render");

    assert!(line.contains(r#""fact_position":"42""#), "{line}");
    assert!(line.contains(r#""kind":"trade""#), "{line}");
    assert!(line.contains(r#""trade_id":"t-1""#), "{line}");
    assert!(line.contains(r#""aggressor":"buyer""#), "{line}");
    assert!(line.contains(r#""price_scaled":"2654375""#), "{line}");
    assert!(line.contains(r#""quantity_scaled":"1500""#), "{line}");
    assert!(line.contains(r#""venue":"venue-a""#), "{line}");
    assert!(line.contains(r#""exchange_ts_ns":"1788000000000000000""#), "{line}");
    assert!(line.contains(r#""received_at_ns":"1788000000001000000""#), "{line}");
}

/// fact_line renders a trade without aggressor when not published.
#[test]
fn fact_line_renders_trade_without_aggressor_when_not_published() {
    let update = make_update(
        MarketFact::Trade(Trade {
            trade_id: "t-2".into(),
            aggressor: Aggressor::NotPublished,
            price_scaled: 2_654_375,
            quantity_scaled: 1_500,
        }),
        ExchangeTime::NotPublished,
        1_788_000_000_001_000_000,
    );
    let event = crate::protocol::fact::fact_line(1, &update, None).expect("trade is a fact");
    let line = crate::protocol::to_line(&event).expect("render");

    assert!(line.contains(r#""trade_id":"t-2""#), "{line}");
    assert!(
        !line.contains(r#""aggressor""#),
        "aggressor should be omitted when not published: {line}"
    );
    assert!(
        !line.contains(r#""exchange_ts_ns""#),
        "exchange_ts_ns should be omitted when not published: {line}"
    );
}

/// fact_line renders a liquidation with forced order side.
#[test]
fn fact_line_renders_liquidation() {
    let update = make_update(
        MarketFact::Liquidation(Liquidation {
            forced_order_side: Side::Sell,
            price_scaled: 2_500_000,
            quantity_scaled: 5_000,
        }),
        ExchangeTime::At { at_ns: 1_788_000_000_000_000_000 },
        1_788_000_000_001_000_000,
    );
    let event = crate::protocol::fact::fact_line(10, &update, Some("venue-a"))
        .expect("liquidation is a fact");
    let line = crate::protocol::to_line(&event).expect("render");

    assert!(line.contains(r#""kind":"liquidation""#), "{line}");
    assert!(line.contains(r#""forced_order_side":"sell""#), "{line}");
    assert!(line.contains(r#""price_scaled":"2500000""#), "{line}");
    assert!(line.contains(r#""quantity_scaled":"5000""#), "{line}");
}

/// fact_line renders funding with rate, scale, and next funding time.
#[test]
fn fact_line_renders_funding() {
    let update = make_update(
        MarketFact::Funding(Funding {
            rate: ScaledDecimal { value_scaled: -5_671, scale: 8 },
            next_funding_time: ExchangeTime::At { at_ns: 1_788_008_000_000_000_000 },
        }),
        ExchangeTime::At { at_ns: 1_788_000_000_000_000_000 },
        1_788_000_000_001_000_000,
    );
    let event =
        crate::protocol::fact::fact_line(5, &update, Some("venue-a")).expect("funding is a fact");
    let line = crate::protocol::to_line(&event).expect("render");

    assert!(line.contains(r#""kind":"funding""#), "{line}");
    assert!(line.contains(r#""rate_scaled":"-5671""#), "{line}");
    assert!(line.contains(r#""rate_scale":8"#), "{line}");
    assert!(line.contains(r#""next_funding_ns":"1788008000000000000""#), "{line}");
}

/// fact_line renders funding without next funding time when not published.
#[test]
fn fact_line_renders_funding_without_next_time() {
    let update = make_update(
        MarketFact::Funding(Funding {
            rate: ScaledDecimal { value_scaled: -5_671, scale: 8 },
            next_funding_time: ExchangeTime::NotPublished,
        }),
        ExchangeTime::NotPublished,
        1_788_000_000_001_000_000,
    );
    let event =
        crate::protocol::fact::fact_line(5, &update, Some("venue-a")).expect("funding is a fact");
    let line = crate::protocol::to_line(&event).expect("render");

    assert!(line.contains(r#""kind":"funding""#), "{line}");
    assert!(
        !line.contains(r#""next_funding_ns""#),
        "next_funding_ns should be omitted when not published: {line}"
    );
}

/// fact_line renders open interest as base quantity.
#[test]
fn fact_line_renders_open_interest_base_quantity() {
    let update = make_update(
        MarketFact::OpenInterest(OpenInterest::BaseQuantity { quantity_scaled: 492_373_720 }),
        ExchangeTime::NotPublished,
        1_788_000_000_001_000_000,
    );
    let event = crate::protocol::fact::fact_line(20, &update, Some("venue-a"))
        .expect("open interest is a fact");
    let line = crate::protocol::to_line(&event).expect("render");

    assert!(line.contains(r#""kind":"open_interest""#), "{line}");
    assert!(line.contains(r#""base_quantity_scaled":"492373720""#), "{line}");
    assert!(!line.contains(r#""quote_value_scaled""#), "{line}");
}

/// fact_line renders open interest as quote value with scale.
#[test]
fn fact_line_renders_open_interest_quote_value() {
    let update = make_update(
        MarketFact::OpenInterest(OpenInterest::QuoteValue {
            value: ScaledDecimal { value_scaled: 332_488, scale: 2 },
        }),
        ExchangeTime::NotPublished,
        1_788_000_000_001_000_000,
    );
    let event = crate::protocol::fact::fact_line(21, &update, Some("venue-a"))
        .expect("open interest is a fact");
    let line = crate::protocol::to_line(&event).expect("render");

    assert!(line.contains(r#""kind":"open_interest""#), "{line}");
    assert!(!line.contains(r#""base_quantity_scaled""#), "{line}");
    assert!(line.contains(r#""quote_value_scaled":"332488""#), "{line}");
    assert!(line.contains(r#""quote_value_scale":2"#), "{line}");
}

/// fact_line renders mark price.
#[test]
fn fact_line_renders_mark_price() {
    let update = make_update(
        MarketFact::MarkPrice { mark_price_scaled: 6_666_660 },
        ExchangeTime::NotPublished,
        1_788_000_000_001_000_000,
    );
    let event = crate::protocol::fact::fact_line(30, &update, Some("venue-a"))
        .expect("mark price is a fact");
    let line = crate::protocol::to_line(&event).expect("render");

    assert!(line.contains(r#""kind":"mark_price""#), "{line}");
    assert!(line.contains(r#""mark_price_scaled":"6666660""#), "{line}");
}

/// fact_line renders index price.
#[test]
fn fact_line_renders_index_price() {
    let update = make_update(
        MarketFact::IndexPrice { index_price_scaled: 6_667_000 },
        ExchangeTime::NotPublished,
        1_788_000_000_001_000_000,
    );
    let event = crate::protocol::fact::fact_line(31, &update, Some("venue-a"))
        .expect("index price is a fact");
    let line = crate::protocol::to_line(&event).expect("render");

    assert!(line.contains(r#""kind":"index_price""#), "{line}");
    assert!(line.contains(r#""index_price_scaled":"6667000""#), "{line}")
}

/// fact_line renders long/short ratio with both shares and period.
#[test]
fn fact_line_renders_long_short_ratio() {
    let update = make_update(
        MarketFact::LongShortRatio(LongShortRatio {
            long_share: ScaledDecimal { value_scaled: 55, scale: 2 },
            short_share: ScaledDecimal { value_scaled: 45, scale: 2 },
            period_ns: 300_000_000_000,
        }),
        ExchangeTime::NotPublished,
        1_788_000_000_001_000_000,
    );
    let event = crate::protocol::fact::fact_line(40, &update, Some("venue-a"))
        .expect("long/short is a fact");
    let line = crate::protocol::to_line(&event).expect("render");

    assert!(line.contains(r#""kind":"long_short_ratio""#), "{line}");
    assert!(line.contains(r#""long_share_scaled":"55""#), "{line}");
    assert!(line.contains(r#""long_share_scale":2"#), "{line}");
    assert!(line.contains(r#""short_share_scaled":"45""#), "{line}");
    assert!(line.contains(r#""short_share_scale":2"#), "{line}");
    assert!(line.contains(r#""period_ns":"300000000000""#), "{line}");
}

/// fact_line renders resolution (won/lost).
#[test]
fn fact_line_renders_resolution() {
    let won = make_update(
        MarketFact::Resolution { won: true },
        ExchangeTime::NotPublished,
        1_788_000_000_001_000_000,
    );
    let event =
        crate::protocol::fact::fact_line(50, &won, Some("venue-a")).expect("resolution is a fact");
    let line = crate::protocol::to_line(&event).expect("render");
    assert!(line.contains(r#""kind":"resolution""#), "{line}");
    assert!(line.contains(r#""won":true"#), "{line}");

    let lost = make_update(
        MarketFact::Resolution { won: false },
        ExchangeTime::NotPublished,
        1_788_000_000_001_000_000,
    );
    let event =
        crate::protocol::fact::fact_line(51, &lost, Some("venue-a")).expect("resolution is a fact");
    let line = crate::protocol::to_line(&event).expect("render");
    assert!(line.contains(r#""kind":"resolution""#), "{line}");
    assert!(line.contains(r#""won":false"#), "{line}");
}

/// values_of returns FactValues for each MarketFact variant.
#[test]
fn values_of_returns_fact_values_for_each_variant() {
    // Trade
    let trade = MarketFact::Trade(Trade {
        trade_id: "t-1".into(),
        aggressor: Aggressor::Buyer,
        price_scaled: 100,
        quantity_scaled: 200,
    });
    let v = values_of(&trade).expect("trade");
    assert!(matches!(v, FactValues::Trade { trade_id, aggressor, price_scaled, quantity_scaled }
        if trade_id == "t-1" && aggressor == Some("buyer".to_string()) && price_scaled == "100" && quantity_scaled == "200"));

    // Liquidation
    let liq = MarketFact::Liquidation(Liquidation {
        forced_order_side: Side::Buy,
        price_scaled: 300,
        quantity_scaled: 400,
    });
    let v = values_of(&liq).expect("liquidation");
    assert!(
        matches!(v, FactValues::Liquidation { forced_order_side, price_scaled, quantity_scaled }
        if forced_order_side == "buy" && price_scaled == "300" && quantity_scaled == "400")
    );

    // Funding
    let funding = MarketFact::Funding(Funding {
        rate: ScaledDecimal { value_scaled: -100, scale: 6 },
        next_funding_time: ExchangeTime::At { at_ns: 1_000_000_000_000_000_000 },
    });
    let v = values_of(&funding).expect("funding");
    assert!(matches!(v, FactValues::Funding { rate_scaled, rate_scale, next_funding_ns }
        if rate_scaled == "-100" && rate_scale == 6 && next_funding_ns == Some("1000000000000000000".to_string())));

    // OpenInterest BaseQuantity
    let oi_base = MarketFact::OpenInterest(OpenInterest::BaseQuantity { quantity_scaled: 500 });
    let v = values_of(&oi_base).expect("oi base");
    assert!(
        matches!(v, FactValues::OpenInterest { base_quantity_scaled, quote_value_scaled, quote_value_scale }
        if base_quantity_scaled == Some("500".to_string()) && quote_value_scaled.is_none() && quote_value_scale.is_none())
    );

    // OpenInterest QuoteValue
    let oi_quote = MarketFact::OpenInterest(OpenInterest::QuoteValue {
        value: ScaledDecimal { value_scaled: 600, scale: 4 },
    });
    let v = values_of(&oi_quote).expect("oi quote");
    assert!(
        matches!(v, FactValues::OpenInterest { base_quantity_scaled, quote_value_scaled, quote_value_scale }
        if base_quantity_scaled.is_none() && quote_value_scaled == Some("600".to_string()) && quote_value_scale == Some(4))
    );

    // MarkPrice
    let mp = MarketFact::MarkPrice { mark_price_scaled: 700 };
    let v = values_of(&mp).expect("mark price");
    assert!(matches!(v, FactValues::MarkPrice { mark_price_scaled } if mark_price_scaled == "700"));

    // IndexPrice
    let ip = MarketFact::IndexPrice { index_price_scaled: 800 };
    let v = values_of(&ip).expect("index price");
    assert!(
        matches!(v, FactValues::IndexPrice { index_price_scaled } if index_price_scaled == "800")
    );

    // LongShortRatio
    let lsr = MarketFact::LongShortRatio(LongShortRatio {
        long_share: ScaledDecimal { value_scaled: 60, scale: 2 },
        short_share: ScaledDecimal { value_scaled: 40, scale: 2 },
        period_ns: 600_000_000_000,
    });
    let v = values_of(&lsr).expect("long short");
    assert!(
        matches!(v, FactValues::LongShortRatio { long_share_scaled, long_share_scale, short_share_scaled, short_share_scale, period_ns }
        if long_share_scaled == "60" && long_share_scale == 2 && short_share_scaled == "40" && short_share_scale == 2 && period_ns == "600000000000")
    );

    // Resolution
    let res = MarketFact::Resolution { won: true };
    let v = values_of(&res).expect("resolution");
    assert!(matches!(v, FactValues::Resolution { won } if won));

    // BookSnapshot returns None
    let snap = MarketFact::BookSnapshot(bijective_model::market::BookSnapshot {
        sequence: bijective_model::Sequence::Numbered(1),
        bids: vec![],
        asks: vec![],
    });
    assert!(values_of(&snap).is_none());

    // BookDelta returns None
    let delta = MarketFact::BookDelta(bijective_model::market::BookDelta {
        sequence: bijective_model::Sequence::NotNumbered,
        changes: vec![],
    });
    assert!(values_of(&delta).is_none());
}

/// open_interest converts OpenInterest to FactValues::OpenInterest.
#[test]
fn open_interest_converts_base_quantity() {
    let oi = OpenInterest::BaseQuantity { quantity_scaled: 1_000 };
    let v = open_interest(oi);
    assert!(
        matches!(v, FactValues::OpenInterest { base_quantity_scaled, quote_value_scaled, quote_value_scale }
        if base_quantity_scaled == Some("1000".to_string()) && quote_value_scaled.is_none() && quote_value_scale.is_none())
    );
}

#[test]
fn open_interest_converts_quote_value() {
    let oi = OpenInterest::QuoteValue { value: ScaledDecimal { value_scaled: 2_000, scale: 3 } };
    let v = open_interest(oi);
    assert!(
        matches!(v, FactValues::OpenInterest { base_quantity_scaled, quote_value_scaled, quote_value_scale }
        if base_quantity_scaled.is_none() && quote_value_scaled == Some("2000".to_string()) && quote_value_scale == Some(3))
    );
}

/// FactValues serialization round-trip.
#[test]
fn fact_values_serialization_round_trip() {
    use serde_json;

    let values = FactValues::Trade {
        trade_id: "t-1".into(),
        aggressor: Some("buyer".into()),
        price_scaled: "100".into(),
        quantity_scaled: "200".into(),
    };
    let json = serde_json::to_string(&values).expect("serialize");
    let parsed: FactValues = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(parsed, values);
}

/// FactValues with missing optional fields serializes correctly.
#[test]
fn fact_values_optional_fields_serialization() {
    use serde_json;

    // Trade without aggressor
    let values = FactValues::Trade {
        trade_id: "t-1".into(),
        aggressor: None,
        price_scaled: "100".into(),
        quantity_scaled: "200".into(),
    };
    let json = serde_json::to_string(&values).expect("serialize");
    assert!(!json.contains("aggressor"), "aggressor should be omitted when None: {json}");

    // Funding without next_funding_ns
    let values =
        FactValues::Funding { rate_scaled: "-100".into(), rate_scale: 6, next_funding_ns: None };
    let json = serde_json::to_string(&values).expect("serialize");
    assert!(
        !json.contains("next_funding_ns"),
        "next_funding_ns should be omitted when None: {json}"
    );

    // OpenInterest with only base quantity
    let values = FactValues::OpenInterest {
        base_quantity_scaled: Some("1000".into()),
        quote_value_scaled: None,
        quote_value_scale: None,
    };
    let json = serde_json::to_string(&values).expect("serialize");
    assert!(
        !json.contains("quote_value_scaled"),
        "quote_value_scaled should be omitted when None: {json}"
    );
    assert!(
        !json.contains("quote_value_scale"),
        "quote_value_scale should be omitted when None: {json}"
    );
}
