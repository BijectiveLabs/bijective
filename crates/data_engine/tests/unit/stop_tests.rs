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

#![cfg(unix)]

use std::time::Duration;

use super::{install, requested};

/// The drill's race: the signal lands before any loop waits on it, and must still end the program.
#[tokio::test]
async fn a_stop_sent_before_anything_waits_is_still_seen() {
    install().unwrap();
    let sent = std::process::Command::new("kill")
        .arg("-TERM")
        .arg(std::process::id().to_string())
        .status()
        .unwrap();
    assert!(sent.success());
    tokio::time::sleep(Duration::from_millis(200)).await;

    let seen = tokio::time::timeout(Duration::from_secs(5), requested()).await;
    assert!(seen.is_ok(), "the stop sent before the wait was lost");

    // Latched: every later wait sees the same request at once.
    let again = tokio::time::timeout(Duration::from_millis(100), requested()).await;
    assert!(again.is_ok(), "a second wait did not see the request");
}
