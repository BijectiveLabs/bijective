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

//! Declare what a venue charges. Refused unless the standing check confirms the venue.
//! Figures are in basis points in the platform's fixed scale: 5.5 basis points is 55000.

use bijective_serialization::signal::fees::Fees;
use bijective_venue_assurance::wire::declare_fees;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [root, venue, taker, maker, source, read_at_ns] = a.as_slice() else {
        eprintln!(
            "usage: declare_fees <store> <venue> <taker> <maker> <source> <read-at-ns>\n\
             \x20      figures in basis points in the fixed scale, positive is a cost"
        );
        std::process::exit(2);
    };

    let fees = Fees {
        venue: venue.clone(),
        taker: taker.parse().expect("a fee in the fixed scale"),
        maker: maker.parse().expect("a fee in the fixed scale"),
        source: source.clone(),
        read_at_ns: read_at_ns.parse().expect("an instant in nanoseconds"),
    };

    match declare_fees(std::path::Path::new(root), &fees) {
        Ok(at) => println!("declared for {venue} at position {at}"),
        Err(e) => {
            eprintln!("refused: {e}");
            std::process::exit(1);
        }
    }
}
