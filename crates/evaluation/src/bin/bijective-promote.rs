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

//! How far a strategy has come towards capital, and what stops it going further.
//! Usage: bijective-promote <store> <strategy-program> <confidence-in-the-fixed-scale>

use bijective_evaluation::promotion::steps::{Known, resolve, walk};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [root, program, confidence] = a.as_slice() else {
        eprintln!("usage: bijective-promote <store> <strategy-program> <confidence>");
        std::process::exit(2);
    };
    let root = std::path::Path::new(root);
    let confidence: i128 = confidence.parse().expect("a critical value in the fixed scale");

    let (strategy, known) = resolve(root, program);
    println!("{program}: strategy {}", &strategy.to_hex()[..16]);
    match known {
        Known::ByFileName => println!("  (found by the name its file suggests)"),
        Known::ByPath => println!("  (found by its path; nothing has run under that name)"),
        _ => {}
    }
    for step in walk(root, program, confidence) {
        println!("  {:<9} {}", format!("{}:", step.stage), step.said);
        if let Some(next) = step.next {
            println!("  next:     {next}");
        }
    }
}
