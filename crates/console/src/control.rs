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

//! What the Control page offers, as a document an application of this origin reads to offer the
//! same commands through the same `/control` form.
//!
//! It gives an application nothing a page does not have: the page carries the same token in its
//! forms. A browser does not let another site read this answer, the form check refuses a post
//! from another origin, and the control engine verifies signature and role on arrival.

use std::collections::BTreeSet;

use serde_json::json;

use crate::desk::Desk;

/// The document's version. A change that breaks a reader raises it.
pub const CONTROL_FORMAT: u64 = 1;

/// The offer as JSON: `issuing` is false, with nothing else to act on, when this console was given
/// no operator.
#[must_use]
pub fn offer(desk: Option<&Desk>, mode: &str, venues: &BTreeSet<String>) -> String {
    let Some(desk) = desk else {
        return json!({ "format": CONTROL_FORMAT, "issuing": false, "mode": mode }).to_string();
    };
    let actions: Vec<&str> = desk.offers().iter().map(|a| a.as_str()).collect();
    json!({
        "format": CONTROL_FORMAT,
        "issuing": true,
        "mode": mode,
        "operator": desk.operator,
        "role": desk.role.as_str(),
        "actions": actions,
        "venues": venues,
        "token": desk.token(),
    })
    .to_string()
}

#[cfg(test)]
#[path = "../tests/unit/control_tests.rs"]
mod tests;
