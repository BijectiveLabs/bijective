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

//! Reading a recording line: the arrival time is part of the frame's record, never invented.

use crate::replay::extract_frame;

#[test]
fn a_recorded_line_yields_its_arrival_time_and_its_frame() {
    let line = r#"{"at_ns":"1787469688200000000","frame":"{\"op\":\"pong\"}"}"#;
    assert_eq!(
        extract_frame(line),
        Some((1_787_469_688_200_000_000, r#"{"op":"pong"}"#.to_string()))
    );
}

/// A replay that defaulted the arrival time would put every record at one instant.
#[test]
fn a_line_without_an_arrival_time_is_refused() {
    assert_eq!(extract_frame(r#"{"frame":"{}"}"#), None);
    assert_eq!(extract_frame(r#"{"at_ns":17,"frame":"{}"}"#), None, "a JSON number is a double");
    assert_eq!(extract_frame(r#"{"at_ns":"soon","frame":"{}"}"#), None);
}
