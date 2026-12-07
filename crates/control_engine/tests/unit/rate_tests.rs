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

use super::{OrderRate, RateWindow};

fn window() -> RateWindow {
    RateWindow::new(OrderRate { orders: 2, per_ns: 100 })
}

#[test]
fn no_window_of_the_rate_holds_more_than_its_orders() {
    let mut w = window();
    assert_eq!(w.wait_ns(0), None);
    w.sent(0);
    assert_eq!(w.wait_ns(10), None);
    w.sent(10);
    assert_eq!(w.wait_ns(50), Some(50), "the submit at 0 leaves the window at 100");
    assert_eq!(w.wait_ns(100), None);
    w.sent(100);
    assert_eq!(w.wait_ns(105), Some(5), "the submit at 10 leaves at 110");
}

#[test]
fn a_venue_rate_refusal_closes_the_window_for_what_it_stated_or_one_window() {
    let mut w = window();
    w.refused(0, Some(30));
    assert_eq!(w.wait_ns(10), Some(20));
    assert_eq!(w.wait_ns(30), None);
    w.refused(40, None);
    assert_eq!(w.wait_ns(40), Some(100));
}
