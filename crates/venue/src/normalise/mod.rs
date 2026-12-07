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

//! Venue decimal strings to platform scaled integers, without a float anywhere.

pub mod decimal;
pub mod outcome;

pub use decimal::{DecimalError, Scale, ScaleError, parse_scaled, render_scaled};
pub use outcome::{Attempted, Rejection, Unknown, VenueOutcome, terms_not_taken};

#[cfg(test)]
#[path = "../../tests/unit/normalise/tests.rs"]
mod tests;
