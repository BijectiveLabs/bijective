# Benchmarking

This guide explains how to run Bijective's measurement scripts, interpret their output, and record reproducible baselines for pull requests and decision records. The policy behind these rules is in [BENCHMARKING.md](../../BENCHMARKING.md).

## Preconditions

1. A Linux host or WSL 2 environment ([Decision 0022](../decisions/0022-a-linux-host-on-every-computer.md)). Strategy runs are bounded by Linux cgroup v2 controllers.
2. A delegated cgroup v2 subtree for `backpressure.sh` and `exchange_cost.sh`, exported as `BIJECTIVE_CGROUP_ROOT`. See [Verify an agent run can be bounded](../how_to/verify_an_agent_run_can_be_bounded.md).
3. Built workspace binaries and examples (`cargo build --offline` and `cargo build --offline --examples` in `crates/strategy_engine` and `crates/serialization`).

## Running the measurement scripts

### 1. Exchange cost and wall-bound sizing

`scripts/measure/exchange_cost.sh` runs both `stepwise` and `whole` exchanges on a fixed window and reports `events/s` and whether each run fits within the supervisor's wall bound:

```bash
systemd-run --user --scope \
  --setenv=BIJECTIVE_CGROUP_ROOT=/sys/fs/cgroup/<delegated-subtree> \
  -- ./scripts/measure/exchange_cost.sh 1000 4000 16000
```

See [Measure what an exchange costs on this node](../how_to/measure_what_an_exchange_costs.md) for how to choose window sizes and read the verdict.

### 2. Live session backpressure

`scripts/measure/backpressure.sh` measures how many seconds a live session's queue holds at given arrival rates under cgroup v2 limits:

```bash
systemd-run --user --scope \
  --setenv=BIJECTIVE_CGROUP_ROOT=/sys/fs/cgroup/<delegated-subtree> \
  -- ./scripts/measure/backpressure.sh 100 1000 5000
```

### 3. Venue arrival rates

`scripts/measure/arrivals.sh` reads a recorded market stream from a store and reports the venue's arrival rate:

```bash
./scripts/measure/arrivals.sh <store-root> <market-stream> [queue-bound]
```

## Recorded baselines

All figures below come from recorded runs in the repository and apply to the stated host and date.

| Component | Date | Host / Setup | Workload | Baseline | Source |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Market journal (per-entry flush) | 2026-11-27 | WSL 2, host disk | 496,461 Bybit linear frames | 163 frames/s (I/O bound, 6.5% CPU) | [Decision 0019](../decisions/0019-market-journal-durable-per-batch.md) |
| Market journal (per-batch flush) | 2026-11-27 | WSL 2, host disk | 496,461 Bybit linear frames | 4,370 frames/s | [Decision 0019](../decisions/0019-market-journal-durable-per-batch.md) |
| Market journal (tmpfs ceiling) | 2026-11-27 | WSL 2, tmpfs | 496,461 Bybit linear frames | 5,150 frames/s (parse/encode bound) | [Decision 0019](../decisions/0019-market-journal-durable-per-batch.md) |
| Strategy exchange (`whole`) | 2026-11-29 | 2 CPU cores, cgroup v2 | `exchange_cost.sh` | 17,000 events/s | [measure_what_an_exchange_costs.md](../how_to/measure_what_an_exchange_costs.md) |
| Strategy exchange (`stepwise`) | 2026-11-29 | 2 CPU cores, cgroup v2 | `exchange_cost.sh` | 8,600 events/s | [measure_what_an_exchange_costs.md](../how_to/measure_what_an_exchange_costs.md) |

## Requirements for new measurements

When adding a benchmark or documenting a performance decision:

1. State the exact command, corpus or window size, and date.
2. Report the machine characteristics (CPU count, kernel, storage type) and cgroup bounds.
3. Identify the bounding resource (disk sync, CPU, IPC, or network) so future changes know what they are trading off.
