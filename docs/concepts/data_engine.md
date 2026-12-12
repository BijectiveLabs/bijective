# Data engine

The Data engine connects to venues, normalises market data, and writes it to the append-only event store and the market archive. Its domain area (`data` in `scripts/ci/areas.txt`) comprises `crates/data_engine` and `crates/archive`, running as the `bijective-data-engine` binary alongside the supporting tools `bijective-import`, `bijective-archive`, and `bijective-journal`.

## Responsibilities

1. Open venue market streams through `crates/adapters/registry` without embedding venue protocol code inside `crates/data_engine`.
2. Record raw venue frames into the durable frame journal (`crates/data_engine/src/journal.rs`) and seal them into Parquet segments in `crates/archive`.
3. Normalise order book snapshots, deltas, trades, funding, open interest, and liquidations into `BookUpdate` and fact layouts (`crates/serialization`), then append them to the market and facts streams.
4. Detect sequence gaps and record explicit gap events (`GapKind`) so downstream consumers see discontinuities.

## Batch durability

By [Decision 0019](../decisions/0019-market-journal-durable-per-batch.md), the live ingest loop applies the arriving frame and drains up to 256 queued events already waiting in the adapter channel before flushing to disk. It writes journal entries and flushes them first, then writes derived tops and facts and flushes each stream once. An idle stream still flushes every frame with no timer delay.

## Failure semantics

- On WebSocket disconnect, the link reconnects, requests a fresh snapshot, marks any missed interval as a gap, and resumes normalising.
- On abnormal exit, the archive quarantines unlisted segment files on the next open (`OpenReport.quarantined`) and rebuilds from the frame journal (`crates/archive/src/compact.rs`, [Market archive](market_archive.md)).
- The Data engine depends only on `core` and `adapters`. It never imports `control` or `strategy` crates and holds no order-submission path.
