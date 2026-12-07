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

//! Secrets broker - the only path from a component to a credential.
//! Design and rationale: `docs/concepts/secrets.md`.

pub mod credential;
pub mod keystore;
pub mod source;

pub use credential::{Credential, KeyMaterial};
pub use keystore::{Keystore, KeystoreError};
pub use source::{DeclaredSource, InitCredentialSource, KeySource, PassphraseSource, SourceError};

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;
