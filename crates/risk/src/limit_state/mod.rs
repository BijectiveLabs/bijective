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

//! Durable limit state: declarations, consumption and releases as events, budget as a replay.

pub mod state;
pub mod wire;

pub use state::{Budget, Holding, LimitState, Limits, Recovery, StateError};
pub use wire::{LimitEvent, ReleaseReason, VERSION, decode, encode};

#[cfg(test)]
#[path = "../../tests/unit/limit_state/tests.rs"]
mod tests;
