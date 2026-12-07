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

//! The first thing a program says on a computer that cannot bound a run.

use super::*;

#[test]
fn linux_is_not_refused() {
    assert_eq!(host_fix("linux"), None);
}

/// The fix is the one for the computer named, and it says where to read more.
#[test]
fn windows_and_macos_are_told_their_own_fix() {
    let windows = host_fix("windows").expect("refused");
    assert!(windows.contains("this is Windows") && windows.contains("wsl --install -d Ubuntu"));
    let macos = host_fix("macos").expect("refused");
    assert!(macos.contains("this is macOS") && macos.contains("Linux virtual machine"));
    for said in [windows, macos, host_fix("freebsd").expect("refused")] {
        assert!(said.contains(INSTALLATION), "{said}");
    }
}
