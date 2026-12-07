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

//! The client's pure pieces: the scales it trades on and query encoding.

use bijective_venue::normalise::Scale;

use super::*;

#[test]
fn only_whole_shares_and_a_grid_of_four_places_or_finer_are_traded() {
    let scale = |digits| Scale::new(digits).expect("scale");

    assert!(scales_of(scale(4), scale(0)).is_ok());
    assert!(scales_of(scale(9), scale(0)).is_ok());
    assert!(scales_of(scale(2), scale(0)).is_err(), "a sub-dollar price cannot be held");
    assert!(scales_of(scale(4), scale(9)).is_err(), "fractional shares are not built");
}

#[test]
fn a_client_identifier_is_percent_encoded() {
    assert_eq!(query_value("bl-1_a.b~c"), "bl-1_a.b~c");
    assert_eq!(query_value("a b/c=d"), "a%20b%2Fc%3Dd");
}
