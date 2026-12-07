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

//! Bybit venue adapter. Design notes: `docs/integrations/bybit.md`.

pub mod book;
pub mod evidence;
pub mod execution;
pub mod feed;
pub mod market;
pub mod message;
pub mod observe;
pub mod private;
pub mod private_session;
pub mod private_stream;
pub mod rest;
pub mod session;
pub mod sign;
pub mod stream;
pub mod transport;

pub use book::{BookError, L2Book, Level};
pub use feed::Feed;
pub use message::{BookUpdateKind, ParseError, VenueMessage, parse};
pub use session::{Action, ConnectionState, Degraded, Event, Failure, Session, SessionError};
pub use stream::run_market_stream;
pub use transport::{Captured, Connection, Notice, Signal};

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;
