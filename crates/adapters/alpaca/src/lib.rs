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

//! Alpaca venue adapter for US equities: the market data stream, and the execution side over
//! its Trading API.
//! Venue sources and behaviour: `docs/integrations/alpaca.md`. The asset class:
//! `docs/decisions/0004-multi-asset-equities.md`.

pub mod evidence;
pub mod market;
pub mod order;
pub mod rest;
pub mod trade_session;
pub mod trade_stream;

pub use market::Feed;
pub use market::stream::run as run_market_stream;

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;
