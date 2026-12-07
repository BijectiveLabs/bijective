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

//! Risk limit evaluation core: decides whether declared limits are breached.
//! Pure computation (no clock, no I/O) so a decision can be reproduced when asked why it fired.

mod amount;
pub use amount::*;
mod scope;
pub use scope::*;
mod limit;
pub use limit::*;
mod safe_state;
pub use safe_state::*;
mod pre_trade;
pub use pre_trade::*;
mod provenance;
pub use provenance::*;

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;
