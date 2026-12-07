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

//! Event store - append-only segments, hash-chained, sealed.
//! Design and rationale: `docs/concepts/event_sourcing.md`.

pub mod cursor;
pub mod digest;
pub mod format;
pub mod retention;
pub mod store;

#[cfg(test)]
#[path = "../tests/unit/cursor_tests.rs"]
mod cursor_tests;
#[cfg(test)]
#[path = "../tests/unit/digest_tests.rs"]
mod digest_tests;
#[cfg(test)]
#[path = "../tests/unit/format_tests.rs"]
mod format_tests;
#[cfg(test)]
#[path = "../tests/unit/store_tests.rs"]
mod store_tests;

pub mod projection;
