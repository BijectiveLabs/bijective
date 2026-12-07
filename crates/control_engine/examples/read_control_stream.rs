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

//! Print what the Control Engine recorded. Read-only: takes no lock, safe against a running node.

use bijective_control_engine::wire::decode;
use bijective_event_store::store::read_range;

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(root), Some(stream)) = (args.next(), args.next()) else {
        eprintln!("usage: read_control_stream <store-root> <stream>");
        std::process::exit(2);
    };

    match read_range(std::path::Path::new(&root), &stream, 0, u64::MAX) {
        Ok(entries) => {
            println!("{} entr(ies)", entries.len());
            for entry in entries {
                match decode(&entry.payload) {
                    Ok(event) => println!("{:>4}  {event:?}", entry.seq),
                    Err(e) => println!("{:>4}  unreadable: {e}", entry.seq),
                }
            }
        }
        Err(e) => {
            eprintln!("{e:?}");
            std::process::exit(1);
        }
    }
}
