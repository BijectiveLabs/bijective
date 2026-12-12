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

use super::*;
use crate::evidence::{Measured, assess as size};
use bijective_event_store::digest::Digest;
use bijective_event_store::store::StreamWriter;
use bijective_strategy_engine::ledger::{RUNS, record};
use bijective_strategy_engine::runs::{Research, RunSpec, ledger::ExitReason};

fn spec(bound: u64) -> RunSpec<Research> {
    RunSpec::<Research>::declare(
        "test-strat",
        Vec::new(),
        std::collections::BTreeMap::new(),
        Some(bound),
        bijective_strategy_engine::runs::Exchange::Stepwise,
    )
    .expect("a research run with a declared position")
}

fn entry(bound: u64, exit: ExitReason, emitted: Digest) -> RunLedgerEntry {
    RunLedgerEntry {
        specification: spec(bound).identity(),
        class: "research".into(),
        started_ns: 10,
        ended_ns: 20,
        exit,
        emitted,
        strategy: Some(spec(bound).strategy()),
        program: None,
        content: Some(Digest([9u8; 32])),
    }
}

fn store(name: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("bijective-path-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn ran(dir: &std::path::Path, bound: u64, exit: ExitReason, emitted: Digest) {
    let mut ledger = StreamWriter::open(dir, RUNS).expect("ledger");
    record(&entry(bound, exit, emitted), &mut ledger).expect("record");
}

fn measured_at(value: i128) -> Vec<Measured> {
    vec![Measured { measure: "net_bps".into(), value }]
}

#[test]
fn identities_returns_empty_for_empty_store() {
    let dir = store("empty");
    let ids = identities(&dir).expect("identities");
    assert!(ids.is_empty());
}

#[test]
fn identities_returns_run_digests() {
    let dir = store("ids");
    let run1 = spec(4_102).identity();
    let run2 = spec(5_000).identity();
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));
    ran(&dir, 5_000, ExitReason::Completed { status: 0 }, Digest([2u8; 32]));

    let ids = identities(&dir).expect("identities");
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&run1));
    assert!(ids.contains(&run2));
}

#[test]
fn every_strategy_lists_strategies() {
    let dir = store("strats");
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));

    let strategies = every_strategy(&dir).expect("every_strategy");
    assert!(!strategies.is_empty());
    assert_eq!(strategies[0].strategy, spec(4_102).strategy());
    assert_eq!(strategies[0].runs, 2);
}

#[test]
fn landed_returns_admitted_proposals() {
    let dir = store("landed");
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));

    let admitted = landed(&dir, spec(4_102).identity()).expect("landed");
    assert!(admitted.is_empty());
}

#[test]
fn gathered_struct_has_correct_fields() {
    let dir = store("gathered");
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));

    let gathered = gather(&dir, spec(4_102).identity()).expect("gather").expect("an entry");
    assert_eq!(gathered.run, spec(4_102).identity());
    assert_eq!(gathered.entry.specification, spec(4_102).identity());
    assert_eq!(gathered.entries.len(), 2);
    assert_eq!(gathered.reproduction, bijective_strategy_engine::Reproduction::Identical);
}

#[test]
fn decide_not_measured_returns_not_measured() {
    let dir = store("decide-not-measured");
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));

    let gathered = gather(&dir, spec(4_102).identity()).expect("gather").expect("an entry");
    let result = decide(&gathered, &Measurement::NotMeasured);
    assert!(matches!(result, Err(Refusal::NotMeasured)));
}

#[test]
fn decide_measured_without_registration_returns_unregistered() {
    let dir = store("decide-unregistered");
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));

    let gathered = gather(&dir, spec(4_102).identity()).expect("gather").expect("an entry");
    let result = decide(
        &gathered,
        &Measurement::Measured {
            measured: &measured_at(40),
            evidence: size(1_000, 19_600, 10_000, 10_000),
        },
    );
    assert!(matches!(
        result,
        Err(Refusal::ClaimNotMet { outcome: crate::evidence::Outcome::Unregistered })
    ));
}

#[test]
fn runs_of_returns_strategy_runs() {
    let dir = store("runs_of");
    ran(&dir, 4_102, ExitReason::Completed { status: 0 }, Digest([1u8; 32]));
    ran(&dir, 4_103, ExitReason::Completed { status: 0 }, Digest([2u8; 32]));

    let runs = runs_of(&dir, spec(4_102).strategy()).expect("runs_of");
    assert_eq!(runs.len(), 2);
    for (digest, class) in runs {
        assert_eq!(class, "research");
        assert!(!digest.0.iter().all(|&b| b == 0));
    }
}
