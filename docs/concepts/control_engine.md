# Control engine

The Control engine owns risk evaluation, pre-trade checks, the single trading state, and the order path. Its domain area (`control` in `scripts/ci/areas.txt`) comprises `crates/control_engine`, `crates/risk`, and `crates/limits`, running as `bijective-control-engine`.

## Responsibilities

1. Maintain the single authoritative `TradingState` (`halted`, `running`, `closing`) and carry out signed operator commands (`commands` stream) via `carry_out_commands`.
2. Evaluate every strategy `Proposal` through `crates/risk` and `crates/limits` across six limit levels before any order can be placed.
3. Mint `Clearance` values inside `crates/control_engine/src/path/` as the sole issuer in the platform (`Order path closed` gate).
4. Route approved orders to a real venue adapter in `live` mode, or to `crates/adapters/simulated` in `paper` and `backtest` modes ([Decision 0015](../decisions/0015-backtest-through-the-order-path.md), [Decision 0018](../decisions/0018-paper-venue-rebuilt-from-its-record.md)).
5. Apply fills, manage linked orders, enforce price collars and expiry sweeps (`crates/control_engine/src/sweep.rs`), and reconcile open orders and positions against the venue.

## Dependency boundaries

Execution depends on risk, and risk never depends on execution. `crates/control_engine` may depend on `core`, `adapters`, and `control` crates (`crates/risk`, `crates/limits`). It never imports `strategy` or `data` crates, reading market data and strategy proposals solely from the event store.

## Failure semantics

- A startup refusal (`Startup::Refused`) or unreadable risk state leaves the node halted before any order path opens.
- An order submission whose HTTP or socket outcome is unknown enters `UNKNOWN` and reconciles by `client_order_id` rather than retrying blindly ([Order lifecycle](order_lifecycle.md), [Reconciliation](reconciliation.md)).
- In `backtest` and `paper` modes, no venue credential is read and no external venue connection is opened (`Replay parity` gate).
