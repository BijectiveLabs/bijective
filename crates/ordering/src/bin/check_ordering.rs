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

//! What the record says about the order things happened in, for an operator reading a node.
//! Usage: bijective-check-ordering <store> [control-stream] [proposal-stream]

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (root, control, proposals) = match a.as_slice() {
        [root] => (root.clone(), "control".to_string(), "proposals".to_string()),
        [root, control, proposals] => (root.clone(), control.clone(), proposals.clone()),
        _ => {
            eprintln!("usage: bijective-check-ordering <store> [control-stream] [proposal-stream]");
            std::process::exit(2);
        }
    };

    match bijective_ordering::audit(std::path::Path::new(&root), &control, &proposals) {
        Ok((read, findings)) if findings.is_empty() => {
            println!("{read} control record(s) read, nothing out of order");
        }
        Ok((read, findings)) => {
            println!("{read} control record(s) read, {} finding(s):", findings.len());
            for finding in &findings {
                println!("  {finding}");
            }
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
