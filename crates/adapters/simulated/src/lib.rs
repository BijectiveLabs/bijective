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
