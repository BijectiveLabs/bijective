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

//! Hyperliquid venue adapter.
//! Venue sources and behaviour: `docs/integrations/hyperliquid.md`.

pub mod evidence;
pub mod feed;
pub mod message;
pub mod observe;
pub mod session;
pub mod stream;
pub mod transport;
pub mod user_session;
pub mod user_stream;
// Private: no signing surface may be reachable from other crates.
mod exchange;
pub mod rest;
mod signing;
mod wire;

pub use feed::Feed;
pub use stream::run as run_market_stream;

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;
