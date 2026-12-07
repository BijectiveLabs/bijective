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

//! The deployment kit: one manifest in, units and an artefact check out.
//!
//! See `docs/concepts/deployment.md`.

pub mod artefact;
pub mod compose;
pub mod manifest;
pub mod notices;
pub mod sequencer;
pub mod units;

pub use artefact::{ArtefactError, Checksums, verify_artefact};
pub use compose::compose;
pub use manifest::{Deployment, ManifestError, Program, ProgramClass};
pub use notices::{
    Attested, NoticesError, collect_texts, distinct_licences, parse_attestation, render,
};
pub use sequencer::{Node, NodeState, ProgramState, assess_node};
pub use units::{Generated, generate};

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;

pub mod host;
