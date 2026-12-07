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

//! The journal codec: every entry round-trips, and the same entry always encodes alike.

use super::*;

#[test]
fn every_entry_round_trips_and_encodes_the_same_way_twice() {
    let entries = [
        JournalEntry::Frame {
            received_at_ns: 1_787_469_688_200_000_000,
            frame: b"{\"op\":\"pong\"}".to_vec(),
        },
        JournalEntry::Frame { received_at_ns: 0, frame: Vec::new() },
        JournalEntry::ContinuityLost { at_ns: 17 },
        JournalEntry::SessionStarted { at_ns: -1 },
        JournalEntry::SessionEnded { at_ns: i128::MAX },
    ];
    for entry in entries {
        let first = encode(&entry).expect("encode");
        assert_eq!(first, encode(&entry).expect("encode"));
        assert_eq!(decode(&first).expect("decode"), entry);
    }
}

#[test]
fn an_entry_of_an_unknown_kind_is_refused() {
    let mut bytes = encode(&JournalEntry::ContinuityLost { at_ns: 1 }).expect("encode");
    bytes[4] = 9;
    assert!(matches!(decode(&bytes), Err(DecodeError::InvalidValue { field: "entry", found: 9 })));
}

#[test]
fn a_payload_of_another_class_is_refused() {
    let link = crate::link::encode(&crate::link::LinkTransition {
        state: bijective_venue::contract::ConnectionState::Disconnected,
        at_ns: 1,
    })
    .expect("encode");
    assert!(matches!(decode(&link), Err(DecodeError::UnknownClass { .. })));
}
