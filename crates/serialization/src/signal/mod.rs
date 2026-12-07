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

//! The layouts that cross between engines.
//! Shared by the Data, Strategy and Control Engines: a layout in either would put one engine's vocabulary in the other's dependency graph.

pub mod command;
pub mod facts;
pub mod feedback;
pub mod fees;
pub mod instruments;
pub mod market;
pub mod node;
pub mod proposal;

pub use command::{Command, Instruction, PositionAdjustment};
pub use market::BookUpdate;
pub use proposal::{VERSION, decode, encode};
