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

//! The stock market data stream: quotes and trades for the subscribed symbols, behind a key id
//! and secret key (Streaming market data). Sources: `docs/integrations/alpaca.md`.

pub mod feed;
pub mod message;
pub mod session;
pub mod stream;

pub use feed::Feed;

#[cfg(test)]
#[path = "../../tests/unit/market_tests.rs"]
mod tests;
