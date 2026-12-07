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

// Copyright 2026 Bijective Labs

//! Polymarket venue adapter: the market stream of its central limit order book, and the signed
//! execution side over its REST interface.
//! Venue sources and behaviour: `docs/integrations/polymarket.md`. The instrument kind:
//! `docs/decisions/0002-prediction-market-outcomes.md`.

pub mod evidence;
pub mod feed;
pub mod message;
pub mod order;
pub mod rest;
pub mod session;
pub mod signing;
pub mod stream;
pub mod transport;

pub use feed::Feed;
pub use stream::run as run_market_stream;

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;
