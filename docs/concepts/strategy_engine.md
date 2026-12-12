# Strategy engine

The Strategy engine supervises sandboxed strategy runs, records deterministic run ledgers, and handles strategy evaluation and promotion. Its domain area (`strategy` in `scripts/ci/areas.txt`) comprises `crates/strategy_engine`, `crates/sandbox`, `crates/evaluation`, `crates/mcp`, and `python/bijective-strategy`, running as `bijective-strategy-engine` alongside `bijective-backtest`, `bijective-paper`, `bijective-promote`, and `bijective-report`.

## Responsibilities

1. Launch each strategy process inside Linux user/network/mount namespaces and delegated cgroup v2 memory and PID bounds via `crates/sandbox` ([Decision 0003](../decisions/0003-sandbox.md), [Decision 0022](../decisions/0022-a-linux-host-on-every-computer.md)).
2. Feed recorded or live market updates to the strategy over stdin/stdout wire framing (`crates/strategy_engine/src/pump.rs`) using either `stepwise` (one turn per event for decision placement) or `whole` exchange.
3. Admit valid proposals to the proposal stream and record each run's specification digest, exit reason, and emitted output digest in the run ledger (`crates/strategy_engine/src/ledger.rs`).
4. Measure execution quality, verify out-of-sample preregistered claims, and enforce the strict promotion sequence `Backtest -> Paper -> Live` in `crates/evaluation` ([Evaluation and promotion](evaluation.md)).
5. Expose research-only tools to external agents through `crates/mcp` with no route to order submission ([Decision 0020](../decisions/0020-mcp-server-for-research-agents.md)).

## Isolation invariants

- `crates/strategy_engine` and `crates/sandbox` never link `crates/risk`, `crates/limits`, `crates/secrets_broker`, or any venue adapter (`Agent environment` gate).
- Strategies produce `Proposal` records only. They hold no credentials and open no network connections.
- If the host lacks Linux cgroup v2 delegation or namespace support, `Startup::Refused` blocks execution rather than running an unbounded strategy process.
