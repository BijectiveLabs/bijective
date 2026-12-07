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

//! The order rate on the order path: a submit the venue's window has no room for is refused
//! before any budget is drawn, and every submit sent is counted against it.

use bijective_venue::normalise::{Rejection, VenueOutcome};

use super::OrderPath;
use crate::rate::{OrderRate, RateWindow};
use crate::wire::RefusalReason;

impl OrderPath {
    /// Bounds the submits to `venue`. A restart starts the window empty.
    pub fn set_order_rate(&mut self, venue: &str, rate: OrderRate) {
        self.rates.insert(venue.to_string(), RateWindow::new(rate));
    }

    pub(super) fn rate_refusal(&self, venue: &str, at_ns: i128) -> Option<RefusalReason> {
        let wait = self.rates.get(venue)?.wait_ns(at_ns)?;
        Some(RefusalReason::RateLimited { retry_after_ns: wait })
    }

    /// Counted whatever the answer: a refused or unknown submit still used the venue's rate.
    pub(super) fn count_submit(&mut self, venue: &str, outcome: &VenueOutcome, at_ns: i128) {
        let Some(window) = self.rates.get_mut(venue) else { return };
        window.sent(at_ns);
        if let VenueOutcome::Rejected(Rejection::RateLimited { retry_after_ns }) = outcome {
            window.refused(at_ns, *retry_after_ns);
        }
    }
}
