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
use bijective_event_store::digest::Digest;
use bijective_event_store::store::StreamWriter;
use bijective_strategy_engine::ledger::{RUNS, record};
use bijective_strategy_engine::runs::{
    Exchange, Research, RunSpec,
    ledger::{ExitReason, RunLedgerEntry},
};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("bijective-steps-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn record_run(dir: &std::path::Path, spec: &RunSpec<Research>, class: &str, emitted: Digest) {
    let mut ledger = StreamWriter::open(dir, RUNS).expect("ledger");
    let entry = RunLedgerEntry {
        specification: spec.identity(),
        class: class.to_string(),
        started_ns: 10,
        ended_ns: 20,
        exit: ExitReason::Completed { status: 0 },
        emitted,
        strategy: Some(spec.strategy()),
        program: None,
        content: Some(Digest([7u8; 32])),
    };
    record(&entry, &mut ledger).expect("record");
}

fn sample_gathered(class: &str) -> Gathered {
    let spec = RunSpec::<Research>::declare(
        "steps-test",
        Vec::new(),
        BTreeMap::new(),
        Some(100),
        Exchange::Stepwise,
    )
    .expect("spec");
    let entry = RunLedgerEntry {
        specification: spec.identity(),
        class: class.to_string(),
        started_ns: 10,
        ended_ns: 20,
        exit: ExitReason::Completed { status: 0 },
        emitted: Digest([1u8; 32]),
        strategy: Some(spec.strategy()),
        program: None,
        content: Some(Digest([2u8; 32])),
    };
    Gathered {
        run: spec.identity(),
        entry: entry.clone(),
        entries: vec![entry],
        reproduction: bijective_strategy_engine::Reproduction::Identical,
        registration: None,
    }
}

#[test]
fn resolve_distinguishes_declared_stem_path_and_neither() {
    let dir = temp_dir("resolve");
    assert_eq!(resolve(&dir, "missing").1, Known::Neither);

    let declared_digest = RunSpec::<Research>::digest_of_name("alpha");
    let declared_spec = RunSpec::<Research>::declare(
        "alpha",
        Vec::new(),
        BTreeMap::new(),
        Some(10),
        Exchange::Stepwise,
    )
    .expect("spec");
    {
        let mut ledger = StreamWriter::open(&dir, RUNS).expect("ledger");
        let entry = RunLedgerEntry {
            specification: declared_spec.identity(),
            class: "research".to_string(),
            started_ns: 10,
            ended_ns: 20,
            exit: ExitReason::Completed { status: 0 },
            emitted: Digest([1u8; 32]),
            strategy: Some(declared_digest),
            program: None,
            content: Some(Digest([7u8; 32])),
        };
        record(&entry, &mut ledger).expect("record");
    }
    assert_eq!(resolve(&dir, "alpha"), (declared_digest, Known::Declared));
    assert_eq!(resolve(&dir, "strategies/alpha.py"), (declared_digest, Known::ByFileName));

    let path_spec = RunSpec::<Research>::declare(
        "strategies/beta.py",
        Vec::new(),
        BTreeMap::new(),
        Some(0),
        Exchange::Whole,
    )
    .expect("spec");
    record_run(&dir, &path_spec, "research", Digest([2u8; 32]));
    assert_eq!(resolve(&dir, "strategies/beta.py").1, Known::ByPath);

    let legacy_dir = temp_dir("resolve-legacy");
    let legacy_spec = RunSpec::<Research>::declare(
        "legacy/gamma.py",
        Vec::new(),
        BTreeMap::new(),
        Some(0),
        Exchange::Whole,
    )
    .expect("spec");
    let mut ledger = StreamWriter::open(&legacy_dir, RUNS).expect("ledger");
    let entry = RunLedgerEntry {
        specification: legacy_spec.identity(),
        class: "research".to_string(),
        started_ns: 10,
        ended_ns: 20,
        exit: ExitReason::Completed { status: 0 },
        emitted: Digest([3u8; 32]),
        strategy: Some(strategy_of("legacy/gamma.py")),
        program: None,
        content: None,
    };
    record(&entry, &mut ledger).expect("record");
    assert_eq!(resolve(&legacy_dir, "legacy/gamma.py").1, Known::ByPath);
}

#[test]
fn walk_reports_empty_store_and_unbounded_runs() {
    let dir = temp_dir("walk-empty");
    let steps = walk(&dir, "unseen", 950_000_000);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].stage, "backtest");
    assert_eq!(steps[0].said, "nothing recorded");
    assert!(steps[0].next.as_deref().unwrap_or("").contains("--to-position"));

    let unbounded = RunSpec::<Research>::declare(
        "only-live",
        Vec::new(),
        BTreeMap::new(),
        Some(10),
        Exchange::Stepwise,
    )
    .expect("spec");
    record_run(&dir, &unbounded, "live", Digest([1u8; 32]));
    let steps = walk(&dir, "only-live", 950_000_000);
    assert_eq!(steps.len(), 1);
    assert!(steps[0].said.contains("none of them bounded"));
}

#[test]
fn walk_stops_at_unreproduced_bounded_run() {
    let dir = temp_dir("walk-unreproduced");
    let spec = RunSpec::<Research>::declare(
        "strat-a",
        Vec::new(),
        BTreeMap::new(),
        Some(50),
        Exchange::Stepwise,
    )
    .expect("spec");
    record_run(&dir, &spec, "research", Digest([1u8; 32]));
    let steps = walk(&dir, "strat-a", 950_000_000);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].stage, "backtest");
    assert!(steps[0].next.as_deref().unwrap_or("").contains("run the same specification again"));
}

#[test]
fn next_action_covers_all_refusal_and_stage_variants() {
    let research = sample_gathered("research");
    let live = sample_gathered("live");
    let d1 = Digest([1u8; 32]);
    let d2 = Digest([2u8; 32]);

    assert!(next_action(&NotCleared::Terms(Refusal::NotReproduced), &research).contains("again"));
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::DidNotReproduce { first: d1, again: d2 }),
            &research
        )
        .contains("different bytes")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::OutputUnusable { exit: "nonzero".into() }),
            &research
        )
        .contains("completion")
    );
    assert!(
        next_action(&NotCleared::Terms(Refusal::NotMeasured), &research)
            .contains("nothing measured")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::ClaimNotMet { outcome: Outcome::Unregistered }),
            &research
        )
        .contains("<to-position>")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::ClaimNotMet { outcome: Outcome::Unregistered }),
            &live
        )
        .contains("declare_claim <store> <program> live")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::ClaimNotMet {
                outcome: Outcome::Unmeasured { measure: "spread_bps".into() }
            }),
            &research
        )
        .contains("spread_bps")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::ClaimNotMet { outcome: Outcome::NotMet { observed: -5 } }),
            &research
        )
        .contains("-5")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::ClaimNotMet {
                outcome: Outcome::WrongRun { registered: d1, ran: d2 }
            }),
            &research
        )
        .contains("another specification")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::ClaimNotMet { outcome: Outcome::Met { observed: 10 } }),
            &research
        )
        .contains("claim was met")
    );
    assert!(next_action(&NotCleared::Terms(Refusal::InSampleOnly), &research).contains("folds"));
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::EvidenceShort {
                evidence: Evidence::Insufficient { required: 10, observed: 4, short_by: 6 }
            }),
            &research
        )
        .contains("6 more observation")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::EvidenceShort {
                evidence: Evidence::Unknowable { cause: EvidenceError::NotPositive }
            }),
            &research
        )
        .contains("no spread")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::EvidenceShort {
                evidence: Evidence::Unknowable { cause: EvidenceError::EffectIsZero }
            }),
            &research
        )
        .contains("threshold is zero")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::EvidenceShort {
                evidence: Evidence::Unknowable { cause: EvidenceError::Overflow }
            }),
            &research
        )
        .contains("too far apart")
    );
    assert!(
        next_action(
            &NotCleared::Terms(Refusal::EvidenceShort {
                evidence: Evidence::Sufficient { required: 10, observed: 12 }
            }),
            &research
        )
        .contains("evidence covers")
    );
    assert!(
        next_action(
            &NotCleared::Stage(StageError::PriorStageWasAnotherStrategy { prior: d1, this: d2 }),
            &live
        )
        .contains("different program")
    );
    assert!(
        next_action(&NotCleared::Stage(StageError::StrategyNotRecorded { run: d1 }), &live)
            .contains("predates the ledger recording strategies")
    );
    assert!(
        next_action(
            &NotCleared::Stage(StageError::PriorStageRanOtherBytes { prior: d1, this: d2 }),
            &live
        )
        .contains("ran version")
    );
    assert!(
        next_action(&NotCleared::Stage(StageError::BytesNotRecorded { run: d1 }), &live)
            .contains("predates the ledger recording which version ran")
    );
}
