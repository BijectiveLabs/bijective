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

//! Reconciliation: what we hold against what the venue says, as of a stated position.
//!
//! No dependencies by design: a component that could reach a venue or a store could also write one.

pub mod classify;
pub mod record;
pub mod resolution;
pub mod signal;

pub use classify::{Divergence, DivergenceClass, MatchKind, ProfileDefect, Report, reconcile};
pub use record::{FallbackKey, Fidelity, PlatformPosition, VenuePosition};
pub use resolution::{Resolution, ResolutionError};
pub use signal::{OpenDivergence, Severity, open_signal};

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;
