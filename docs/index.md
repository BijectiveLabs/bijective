# Bijective Documentation

Trading systems often separate research scripts from live execution, letting strategies drift between backtest and production or reach a venue without an enforced risk check and audit trail. Bijective is a self-hosted Rust trading platform built so every run mode shares one order path, every order passes a mandatory risk gate, and every decision can be replayed from an append-only record.

| Section | Contents |
|---|---|
| [Getting started](getting_started/index.md) | Requirements, building, and a first strategy run |
| [Concepts](concepts/index.md) | How the platform is built and why |
| [How-to guides](how_to/index.md) | Procedures for operating a node, each bound to a drill |
| [Integrations](integrations/index.md) | Venue adapters, their sources and venue behaviour |
| [Developer guide](developer_guide/index.md) | Standards, testing, gates and extending the platform |
| [Decision records](decisions/index.md) | Decisions that change what the platform measures, records or refuses |

API reference is generated from the source with `cargo doc --workspace --no-deps --open`.
