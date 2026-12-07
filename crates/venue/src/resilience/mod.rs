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

//! What every venue adapter needs to survive an unreliable venue, written once: how long to wait
//! before trying again, when to stop trying, and how fast to ask.
//!
//! Each piece is a pure value. Time is passed in as nanoseconds and randomness is a trait the
//! caller supplies, so a session that uses them stays a function of its inputs and a replay of it
//! decides the same way.

pub mod backoff;
pub mod breaker;
pub mod budget;
pub mod gate;
pub mod jitter;

pub use backoff::{Backoff, BackoffError};
pub use breaker::{BreakerConfig, BreakerError, CircuitBreaker, CircuitState, Permit};
pub use budget::{BudgetError, Quota, RequestBudget};
pub use gate::{
    CallClass, CallGate, CallResult, GateConfig, GateError, Held, HttpReply, call_result_for_http,
    retry_after_from_header,
};
pub use jitter::{Fixed, Jitter, SplitMix64};
