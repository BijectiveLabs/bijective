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

//! An MCP server over stdio for research agents (decision 0020).
//!
//! Every tool is a platform program run as a child process inside one workspace directory, so the
//! server adds no logic of its own to a result and links no engine. It cannot reach a credential,
//! a venue or the order path, and the `Agent environment` gate keeps it that way.

pub mod protocol;
pub mod tools;

mod panels;
mod run;
mod workspace;

pub use tools::Context;
pub use workspace::Workspace;
