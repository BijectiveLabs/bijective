# Benchmarking

Bijective is performance-sensitive trading software. This policy states what the platform measures, which scripts and controls it uses, and how engineers record performance evidence for changes and decision records.

For commands, cgroup setup, and recorded baselines, see [`docs/developer_guide/benchmarking.md`](docs/developer_guide/benchmarking.md).

## Purpose

Benchmarks provide reproducible numbers for node sizing, comparing implementation paths, and confirming whether an optimization justifies added complexity. Decision records that trade off throughput, latency, durability, or memory bounds (`docs/decisions/`) rely on recorded measurements rather than estimates.

## Principles

1. Measure before optimizing. Profile or run the relevant measurement script before changing a hot path.
2. Compare equivalent runs. Keep the workload, corpus or window size, machine, and cgroup bounds fixed when comparing before and after.
3. State the machine and bounding factor. Every published figure names the host hardware, date, input corpus, and what bounded the run (disk flush, CPU, or IPC).
4. Target hot paths and sizing boundaries. Measure market journal ingest, strategy exchange cost, queue backpressure, archive compaction, and the order path. Cold paths such as startup or configuration parsing do not need dedicated benchmarks.

## What we measure

The repository carries reproducible measurement scripts under `scripts/measure/`:

| Script | Target | What it measures |
| :--- | :--- | :--- |
| `scripts/measure/arrivals.sh` | `crates/strategy_engine/examples/measure_arrivals.rs` | Venue message arrival rate from a recorded market stream |
| `scripts/measure/backpressure.sh` | `crates/strategy_engine/examples/measure_backpressure.rs` | Live session queue capacity in seconds at caller-stated arrival rates |
| `scripts/measure/exchange_cost.sh` | `crates/strategy_engine/examples/turn_taker.rs` and `bijective-strategy-engine` | Stepwise vs. whole exchange throughput (`events/s`) and wall-bound fit |

Operational usage for exchange sizing is documented in [`docs/how_to/measure_what_an_exchange_costs.md`](docs/how_to/measure_what_an_exchange_costs.md).

## Recording results

- Decision records (`docs/decisions/`) that alter I/O, batching, serialization, or execution paths include a measurement table with the date, host, corpus, pre-change baseline, and post-change result. See [Decision 0019](docs/decisions/0019-market-journal-durable-per-batch.md) for the reference format.
- Pull requests that change a hot path report the command run, the hardware, and the before/after numbers in the pull request description.
- Documentation figures must come from a recorded run and carry the date and host context (`CLAUDE.md` 2.17).
