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

//! The simulated venue: a deterministic matching engine behind the venue execution contract.
//!
//! It matches against the recorded book under declared fill and latency models, keeps its own
//! orders through the platform's lifecycle, and reports what it holds as venue evidence, so a
//! research or paper run produces fills, positions and reconciliation through the same code as a
//! live run. It opens nothing and reads no clock. Design notes: `docs/concepts/simulated_venue.md`.

pub mod account;
pub mod book;
pub mod engine;
pub mod model;
pub mod venue;

pub use account::{Account, FeeRates, MONEY_SCALE};
pub use engine::{Engine, Restored};
pub use model::{FillModel, LatencyModel, MATCHING_VERSION, SimulationModel};
pub use venue::SimulatedVenue;

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;

#[cfg(test)]
mod venue_tests {
    use super::*;
    use bijective_model::market::{BookLevel, BookSnapshot, ExchangeTime, MarketFact, MarketRecord};
    use bijective_model::{Sequence, Side, VenueSymbol};
    use bijective_venue::profile::{CapabilityDeclaration, VenueProfile};

    fn declaration() -> CapabilityDeclaration {
        let profile = r#"{
            "format": 1, "venue": "simulated", "verified_at": null,
            "transports": { "stream": { "funding": { "model": "continuous" }, "data_classes": ["depth"], "max_staleness_ns": "1000000000" } },
            "reduce_only": "placement-precondition", "order_types": [{ "name": "limit", "native": true }],
            "instruments": [{ "symbol": "AAA", "id": "sim.aaa", "kind": "perpetual", "settlement_currency": "usdt",
                "quote_currency": "usdt",
                "precision": { "price_scale": 2, "quantity_scale": 3, "price_tick": "10", "quantity_lot": "1",
                    "price_validity": { "rule": "increment-only" } },
                "minimum_size": "2", "minimum_notional": "1", "status": "trading" }],
            "identifier_rules": { "allowed": "abcdefghijklmnopqrstuvwxyz0123456789-", "max_len": 36 },
            "transformations": [],
            "support": { "venue": "simulated", "depth": "full", "debuggable_to_root_cause": true }
        }"#;
        CapabilityDeclaration::from_profile(&VenueProfile::from_json(profile).expect("profile"))
    }

    fn model() -> SimulationModel {
        SimulationModel { fill: FillModel::TradeThrough, latency: LatencyModel { submit_ns: 0, cancel_ns: 0 } }
    }

    fn book(at: i128) -> MarketRecord {
        MarketRecord {
            instrument: VenueSymbol::new("AAA"),
            exchange_time: ExchangeTime::At { at_ns: at },
            received_at_ns: at,
            fact: MarketFact::BookSnapshot(BookSnapshot {
                sequence: Sequence::Numbered(1),
                bids: vec![BookLevel { price_scaled: 990, quantity_scaled: 5 }, BookLevel { price_scaled: 980, quantity_scaled: 5 }],
                asks: vec![BookLevel { price_scaled: 1_000, quantity_scaled: 5 }, BookLevel { price_scaled: 1_010, quantity_scaled: 5 }],
            }),
        }
    }

    fn order(id: &str, side: Side, quantity: i128, price: Option<i128>) -> bijective_model::OrderRequest {
        bijective_model::OrderRequest {
            client_id: id.into(),
            instrument: "AAA".into(),
            side,
            quantity_scaled: quantity,
            price_scaled: price,
            reduce_only: false,
            terms: Default::default(),
        }
    }

    #[test]
    fn simulated_venue_new_creates_instance() {
        let venue = SimulatedVenue::new(declaration(), model());
        assert!(!venue.engine().ledger().orders().next().is_some());
    }

    #[test]
    fn simulated_venue_with_account_creates_instance() {
        let account = Account::new(
            [("usdt".to_string(), 1_000_000)].into_iter().collect(),
            FeeRates { taker_bps_scaled: Some(1_000_000_000), maker_bps_scaled: None },
        );
        let venue = SimulatedVenue::with_account(declaration(), model(), account);
        assert!(!venue.engine().ledger().orders().next().is_some());
    }

    #[test]
    fn engine_accessors_return_engine() {
        let mut venue = SimulatedVenue::new(declaration(), model());
        let engine_ptr = venue.engine() as *const Engine;
        let engine_mut_ptr = venue.engine_mut() as *const Engine;
        assert_eq!(engine_ptr, engine_mut_ptr);
    }

    #[test]
    fn account_now_returns_snapshot_with_positions() {
        let mut venue = SimulatedVenue::new(declaration(), model());
        venue.engine_mut().on_record(&book(1));
        venue.engine_mut().submit(&declaration(), &order("a", Side::Buy, 8, Some(1_010)), 2);
        venue.engine_mut().settle(2);

        let account = venue.account_now(3).expect("account");
        assert_eq!(account.positions.len(), 1);
        assert_eq!(account.positions[0].instrument, VenueSymbol::new("AAA"));
        assert_eq!(account.positions[0].quantity_scaled, 8);
        // Entry price = (5*1000 + 3*1010) / 8 = 8030/8 = 1003 (truncated)
        assert_eq!(account.positions[0].entry_price_scaled, 1_003);
    }

    #[test]
    fn account_now_with_no_positions_returns_empty() {
        let venue = SimulatedVenue::new(declaration(), model());
        let account = venue.account_now(0).expect("account");
        assert!(account.positions.is_empty());
    }
}
