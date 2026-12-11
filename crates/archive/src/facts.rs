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

//! The facts table: every market record that is not a book, one row each.
//!
//! One table rather than one per kind: the kinds share their identity columns, a reader filters by
//! `kind`, and a kind added later adds rows, not files. A column a kind does not use is absent in
//! its rows, never zero. A kind no adapter produces yet (the long/short ratio) has no row and is
//! counted by the writer as not archived. Its frames are in the journal.

use std::sync::Arc;

use bijective_model::Side;
use bijective_model::market::{
    Aggressor, ExchangeTime, Funding, MarketFact, MarketRecord, OpenInterest, ScaledDecimal,
};

use crate::columns::{Column, ints, opt_i64, optional, required, rows_in, texts};
use crate::error::ArchiveError;
use crate::rows::narrow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactKind {
    Trade,
    Liquidation,
    Funding,
    /// In base quantity.
    OpenInterest,
    /// In quote value, where the venue states it so. Never converted from base quantity.
    OpenInterestValue,
    Mark,
    Index,
    /// `value_scaled` is 1 for the outcome that won and 0 for one that lost, at scale 0.
    Resolution,
}

/// The aggressor of a trade, or the side of a liquidation's forced order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactSide {
    Buyer,
    Seller,
    Buy,
    Sell,
}

pub const KINDS: [(&str, FactKind); 8] = [
    ("trade", FactKind::Trade),
    ("liquidation", FactKind::Liquidation),
    ("funding", FactKind::Funding),
    ("open_interest", FactKind::OpenInterest),
    ("open_interest_value", FactKind::OpenInterestValue),
    ("mark", FactKind::Mark),
    ("index", FactKind::Index),
    ("resolution", FactKind::Resolution),
];

pub const SIDES: [(&str, FactSide); 4] = [
    ("buyer", FactSide::Buyer),
    ("seller", FactSide::Seller),
    ("buy", FactSide::Buy),
    ("sell", FactSide::Sell),
];

pub fn name_of<T: PartialEq + Copy>(table: &[(&'static str, T)], value: T) -> &'static str {
    table.iter().find(|(_, v)| *v == value).map_or("", |(n, _)| n)
}

pub fn value_of<T: Copy>(table: &[(&str, T)], name: &str, column: &str) -> Result<T, String> {
    table
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, v)| *v)
        .ok_or_else(|| format!("{column} holds {name}"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactRow {
    pub journal_seq: u64,
    pub record_in_frame: u32,
    pub received_at_ns: i64,
    pub exchange_time_ns: Option<i64>,
    pub instrument: Arc<str>,
    pub kind: FactKind,
    pub side: Option<FactSide>,
    pub trade_id: Option<String>,
    /// At the venue's price scale: a trade's or liquidation's price, or the mark or index price.
    pub price_scaled: Option<i64>,
    /// At the venue's quantity scale: a trade's or liquidation's size, or open interest in base.
    pub quantity_scaled: Option<i64>,
    /// A figure with its own scale: the funding rate as written, or open interest in quote.
    pub value_scaled: Option<i64>,
    pub value_scale: Option<u8>,
    pub next_funding_ns: Option<i64>,
}

fn at(time: ExchangeTime, field: &'static str) -> Result<Option<i64>, ArchiveError> {
    match time {
        ExchangeTime::At { at_ns } => Ok(Some(narrow(field, at_ns)?)),
        ExchangeTime::NotPublished => Ok(None),
    }
}

/// The row for a record that is not a book, `None` for a kind with no columns yet.
/// Precondition: the record is not a book snapshot or delta. Those are `book` rows.
pub fn fact_row(
    record: &MarketRecord,
    journal_seq: u64,
    record_in_frame: u32,
) -> Result<Option<FactRow>, ArchiveError> {
    let mut row = FactRow {
        journal_seq,
        record_in_frame,
        received_at_ns: narrow("received time", record.received_at_ns)?,
        exchange_time_ns: at(record.exchange_time, "exchange time")?,
        instrument: Arc::from(record.instrument.as_str()),
        kind: FactKind::Mark,
        side: None,
        trade_id: None,
        price_scaled: None,
        quantity_scaled: None,
        value_scaled: None,
        value_scale: None,
        next_funding_ns: None,
    };
    let decimal =
        |d: ScaledDecimal| narrow("value", d.value_scaled).map(|v| (Some(v), Some(d.scale)));
    match &record.fact {
        MarketFact::Trade(t) => {
            row.kind = FactKind::Trade;
            row.side = match t.aggressor {
                Aggressor::Buyer => Some(FactSide::Buyer),
                Aggressor::Seller => Some(FactSide::Seller),
                Aggressor::NotPublished => None,
            };
            row.trade_id = Some(t.trade_id.clone());
            row.price_scaled = Some(narrow("price", t.price_scaled)?);
            row.quantity_scaled = Some(narrow("quantity", t.quantity_scaled)?);
        }
        MarketFact::Liquidation(l) => {
            row.kind = FactKind::Liquidation;
            row.side = Some(match l.forced_order_side {
                Side::Buy => FactSide::Buy,
                Side::Sell => FactSide::Sell,
            });
            row.price_scaled = Some(narrow("price", l.price_scaled)?);
            row.quantity_scaled = Some(narrow("quantity", l.quantity_scaled)?);
        }
        MarketFact::Funding(Funding { rate, next_funding_time }) => {
            row.kind = FactKind::Funding;
            (row.value_scaled, row.value_scale) = decimal(*rate)?;
            row.next_funding_ns = at(*next_funding_time, "next funding time")?;
        }
        MarketFact::OpenInterest(OpenInterest::BaseQuantity { quantity_scaled }) => {
            row.kind = FactKind::OpenInterest;
            row.quantity_scaled = Some(narrow("quantity", *quantity_scaled)?);
        }
        MarketFact::OpenInterest(OpenInterest::QuoteValue { value }) => {
            row.kind = FactKind::OpenInterestValue;
            (row.value_scaled, row.value_scale) = decimal(*value)?;
        }
        MarketFact::MarkPrice { mark_price_scaled } => {
            row.kind = FactKind::Mark;
            row.price_scaled = Some(narrow("price", *mark_price_scaled)?);
        }
        MarketFact::IndexPrice { index_price_scaled } => {
            row.kind = FactKind::Index;
            row.price_scaled = Some(narrow("price", *index_price_scaled)?);
        }
        MarketFact::LongShortRatio(_) => return Ok(None),
        MarketFact::Resolution { won } => {
            row.kind = FactKind::Resolution;
            (row.value_scaled, row.value_scale) = (Some(i64::from(*won)), Some(0));
        }
        MarketFact::BookSnapshot(_) | MarketFact::BookDelta(_) => {
            return Err(ArchiveError::NoTable { class: "book record in the facts table" });
        }
    }
    Ok(Some(row))
}

fn text_column(values: impl Iterator<Item = Option<String>>) -> Column {
    let (values, defs) = optional(values);
    Column::Text { values, defs: Some(defs) }
}

pub fn fact_columns(rows: &[FactRow]) -> Vec<Column> {
    vec![
        Column::I64 { values: rows.iter().map(|r| r.journal_seq as i64).collect(), defs: None },
        Column::I32 { values: rows.iter().map(|r| r.record_in_frame as i32).collect(), defs: None },
        Column::I64 { values: rows.iter().map(|r| r.received_at_ns).collect(), defs: None },
        opt_i64(rows.iter().map(|r| r.exchange_time_ns)),
        Column::Text {
            values: rows.iter().map(|r| r.instrument.to_string()).collect(),
            defs: None,
        },
        Column::Text {
            values: rows.iter().map(|r| name_of(&KINDS, r.kind).to_string()).collect(),
            defs: None,
        },
        text_column(rows.iter().map(|r| r.side.map(|s| name_of(&SIDES, s).to_string()))),
        text_column(rows.iter().map(|r| r.trade_id.clone())),
        opt_i64(rows.iter().map(|r| r.price_scaled)),
        opt_i64(rows.iter().map(|r| r.quantity_scaled)),
        opt_i64(rows.iter().map(|r| r.value_scaled)),
        {
            let (values, defs) = optional(rows.iter().map(|r| r.value_scale.map(i32::from)));
            Column::I32 { values, defs: Some(defs) }
        },
        opt_i64(rows.iter().map(|r| r.next_funding_ns)),
    ]
}

/// The facts table has 13 columns, in `fact_columns` order.
pub fn fact_rows_from(columns: &[Column]) -> Result<Vec<FactRow>, String> {
    if columns.len() != 13 {
        return Err(format!("{} columns, the facts table has 13", columns.len()));
    }
    let n = rows_in(columns);
    let c: Vec<Vec<Option<i64>>> = [0, 1, 2, 3, 8, 9, 10, 11, 12]
        .iter()
        .map(|i| ints(&columns[*i], n, "integer column"))
        .collect::<Result<_, _>>()?;
    let t: Vec<Vec<Option<String>>> = [4, 5, 6, 7]
        .iter()
        .map(|i| texts(&columns[*i], n, "text column"))
        .collect::<Result<_, _>>()?;
    (0..n)
        .map(|i| {
            let kind = required(t[1][i].as_deref(), "kind")?;
            let side = t[2][i].as_deref().map(|s| value_of(&SIDES, s, "side")).transpose()?;
            let value_scale = c[7][i]
                .map(|s| u8::try_from(s).map_err(|_| format!("value_scale holds {s}")))
                .transpose()?;
            Ok(FactRow {
                journal_seq: required(c[0][i], "journal_seq")? as u64,
                record_in_frame: required(c[1][i], "record_in_frame")? as u32,
                received_at_ns: required(c[2][i], "received_at")?,
                exchange_time_ns: c[3][i],
                instrument: Arc::from(required(t[0][i].as_deref(), "instrument")?),
                kind: value_of(&KINDS, kind, "kind")?,
                side,
                trade_id: t[3][i].clone(),
                price_scaled: c[4][i],
                quantity_scaled: c[5][i],
                value_scaled: c[6][i],
                value_scale,
                next_funding_ns: c[8][i],
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};

    use bijective_model::market::{
        Aggressor, ExchangeTime, Funding, Liquidation, MarketFact, MarketRecord, OpenInterest,
        ScaledDecimal, Trade,
    };
    use bijective_model::{Side, VenueSymbol};

    use super::*;
    use crate::{ArchiveConfig, ArchiveWriter, all_fact_rows, compact, newest_fact_rows, verify};

    /// 2026-11-03 00:00:00 UTC.
    const DAY: i128 = 1_793_664_000_000_000_000;

    fn root(name: &str) -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("bl-facts-{}-{name}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn config(root: &Path) -> ArchiveConfig {
        ArchiveConfig {
            root: root.to_path_buf(),
            venue: "venue-a".into(),
            price_scale: 2,
            quantity_scale: 3,
        }
    }

    fn record(at: i128, fact: MarketFact) -> MarketRecord {
        MarketRecord {
            instrument: VenueSymbol::new("BTCUSDT"),
            exchange_time: ExchangeTime::At { at_ns: at - 1_000 },
            received_at_ns: at,
            fact,
        }
    }

    fn facts() -> Vec<MarketRecord> {
        vec![
            record(
                DAY + 1,
                MarketFact::Trade(Trade {
                    trade_id: "t-1".into(),
                    aggressor: Aggressor::Seller,
                    price_scaled: 1_000_050,
                    quantity_scaled: 7,
                }),
            ),
            record(
                DAY + 2,
                MarketFact::Liquidation(Liquidation {
                    forced_order_side: Side::Buy,
                    price_scaled: 999_900,
                    quantity_scaled: 2_000,
                }),
            ),
            record(
                DAY + 3,
                MarketFact::Funding(Funding {
                    rate: ScaledDecimal { value_scaled: -5_671, scale: 8 },
                    next_funding_time: ExchangeTime::At { at_ns: DAY + 8 * 3_600_000_000_000 },
                }),
            ),
            record(
                DAY + 4,
                MarketFact::OpenInterest(OpenInterest::BaseQuantity { quantity_scaled: 492_373_720 }),
            ),
            record(
                DAY + 5,
                MarketFact::OpenInterest(OpenInterest::QuoteValue {
                    value: ScaledDecimal { value_scaled: 332_488, scale: 2 },
                }),
            ),
            record(DAY + 6, MarketFact::MarkPrice { mark_price_scaled: 6_666_660 }),
            record(DAY + 7, MarketFact::IndexPrice { index_price_scaled: 6_667_000 }),
        ]
    }

    fn session(root: &Path, records: &[MarketRecord]) -> crate::ArchiveCounts {
        let (mut w, _) = ArchiveWriter::open(config(root), DAY).expect("open");
        for (seq, r) in records.iter().enumerate() {
            w.append_record(r, seq as u64 + 1, 0).expect("append");
        }
        w.close(DAY + 60_000_000_000).expect("close")
    }

    #[test]
    fn every_kind_the_adapters_produce_reads_back_as_it_was_written() {
        let r = root("roundtrip");
        let counts = session(&r, &facts());
        assert_eq!(counts.not_archived, 0, "every kind produced has a table");

        let expected: Vec<FactRow> = facts()
            .iter()
            .enumerate()
            .map(|(seq, rec)| fact_row(rec, seq as u64 + 1, 0).expect("a fact").expect("a row"))
            .collect();
        assert_eq!(all_fact_rows(&config(&r)).expect("read"), expected);

        let kinds: Vec<FactKind> = expected.iter().map(|f| f.kind).collect();
        assert_eq!(
            kinds,
            [
                FactKind::Trade,
                FactKind::Liquidation,
                FactKind::Funding,
                FactKind::OpenInterest,
                FactKind::OpenInterestValue,
                FactKind::Mark,
                FactKind::Index,
            ]
        );
        assert_eq!(expected[0].side, Some(FactSide::Seller));
        assert_eq!(expected[0].trade_id.as_deref(), Some("t-1"));
        assert_eq!((expected[2].value_scaled, expected[2].value_scale), (Some(-5_671), Some(8)));
        assert!(verify(&config(&r)).expect("verify").is_sound());
    }

    #[test]
    fn the_same_facts_produce_the_same_bytes() {
        let (a, b) = (root("det-a"), root("det-b"));
        session(&a, &facts());
        session(&b, &facts());
        let bytes = |r: &Path| {
            let dir = config(r).venue_dir().join("facts");
            crate::writer::files_under(&dir)
                .unwrap()
                .into_iter()
                .map(|p| std::fs::read(p).unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(bytes(&a).len(), 1);
        assert_eq!(bytes(&a), bytes(&b));
    }

    /// A kind no adapter produces yet is counted, never fatal.
    #[test]
    fn a_kind_with_no_columns_yet_is_counted() {
        let ratio = record(
            DAY + 1,
            MarketFact::LongShortRatio(bijective_model::market::LongShortRatio {
                long_share: ScaledDecimal { value_scaled: 55, scale: 2 },
                short_share: ScaledDecimal { value_scaled: 45, scale: 2 },
                period_ns: 300_000_000_000,
            }),
        );
        assert_eq!(fact_row(&ratio, 1, 0).expect("not refused"), None);
        let counts = session(&root("ratio"), &[ratio]);
        assert_eq!((counts.not_archived, counts.sealed_rows), (1, 0));
    }

    #[test]
    fn a_facts_partition_compacts_and_reads_the_same() {
        let r = root("compact");
        let mut later = facts();
        for (n, rec) in later.iter_mut().enumerate() {
            rec.received_at_ns += 60_000_000_000 + n as i128;
        }
        let mut all = facts();
        all.extend(later);
        session(&r, &all);
        let before = all_fact_rows(&config(&r)).unwrap();
        let done = compact(&config(&r), "facts", "2026-11-03").expect("compacted");
        assert_eq!(done.inputs, 2);
        assert_eq!(all_fact_rows(&config(&r)).unwrap(), before);
    }

    /// Three windows: two on the first day, one on the next, seven facts each.
    fn three_windows() -> Vec<MarketRecord> {
        let mut all = Vec::new();
        for offset in [0, 60_000_000_000, 86_400_000_000_000] {
            let mut window = facts();
            for rec in &mut window {
                rec.received_at_ns += offset;
            }
            all.extend(window);
        }
        all
    }

    /// A compaction lists the first day after the second. The newest file is still the second day's.
    #[test]
    fn the_newest_facts_are_by_time_not_by_manifest_order_and_carry_the_declared_scales() {
        let r = root("newest");
        session(&r, &three_windows());
        compact(&config(&r), "facts", "2026-11-03").expect("compacted");

        let newest = newest_fact_rows(&r, "venue-a", 7).expect("read").expect("facts");
        assert_eq!((newest.price_scale, newest.quantity_scale), (2, 3));
        let seqs: Vec<u64> = newest.rows.iter().map(|f| f.journal_seq).collect();
        assert_eq!(seqs, (15..=21).collect::<Vec<u64>>(), "only the second day's file fits");

        let all = newest_fact_rows(&r, "venue-a", 21).expect("read").expect("facts");
        let seqs: Vec<u64> = all.rows.iter().map(|f| f.journal_seq).collect();
        assert_eq!(seqs, (1..=21).collect::<Vec<u64>>(), "in journal order");
    }

    #[test]
    fn the_newest_file_is_read_whatever_the_budget_and_a_venue_with_none_is_none() {
        let r = root("budget");
        session(&r, &facts());
        let newest = newest_fact_rows(&r, "venue-a", 0).expect("read").expect("facts");
        assert_eq!(newest.rows.len(), 7);
        assert_eq!(newest_fact_rows(&r, "venue-b", 100).expect("read"), None);
    }

    /// A resolution is a row of its own kind: 1 for the outcome that won, 0 for one that lost.
    #[test]
    fn a_resolution_reads_back_as_won_or_lost() {
        let r = root("resolution");
        let written = [
            record(DAY + 1, MarketFact::Resolution { won: true }),
            record(DAY + 2, MarketFact::Resolution { won: false }),
        ];
        let counts = session(&r, &written);
        assert_eq!(counts.not_archived, 0);

        let rows = all_fact_rows(&config(&r)).expect("read");
        let read: Vec<(FactKind, Option<i64>, Option<u8>)> =
            rows.iter().map(|f| (f.kind, f.value_scaled, f.value_scale)).collect();
        assert_eq!(
            read,
            [(FactKind::Resolution, Some(1), Some(0)), (FactKind::Resolution, Some(0), Some(0))]
        );
    }
}

