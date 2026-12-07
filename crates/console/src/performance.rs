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

//! The open format of the `performance` stream: what one strategy's orders on one instrument
//! came to, as a program that read the record concluded, one JSON object per entry. See
//! `docs/concepts/observability.md`, "Strategy performance".
//!
//! The console reads the stream and writes nothing to it. `encode` is here so that a writer,
//! the platform's or a third party's, produces exactly what `decode` accepts.

use serde_json::{Map, Value, json};

/// The stream the console reads strategy performance from.
pub const PERFORMANCE: &str = "performance";

/// The performance of the node of `mode`: `performance` for live, `performance-<mode>` for the
/// others, kept apart like the node's own streams.
#[must_use]
pub fn stream_of(mode: &str) -> String {
    if mode == "live" { PERFORMANCE.to_string() } else { format!("{PERFORMANCE}-{mode}") }
}

/// Each run mode and its performance stream, live first.
#[must_use]
pub fn every_mode() -> Vec<(String, String)> {
    use bijective_serialization::signal::node::{BACKTEST, LIVE, PAPER};
    [LIVE, PAPER, BACKTEST].iter().map(|n| (n.mode.to_string(), stream_of(n.mode))).collect()
}

/// The format's version, in every entry. A change that breaks a reader raises it.
pub const PERFORMANCE_FORMAT: u64 = 1;

/// The horizons the console shows a markout at, in seconds. A writer measures at these.
pub const MARKOUT_HORIZONS_S: [u64; 5] = [1, 5, 10, 30, 60];

/// How far the market moved from a fill's price, a horizon after the fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Markout {
    pub horizon_s: u64,
    /// Basis points, notional-weighted over the fills measured. Positive is in the fill's favour.
    pub bps: Option<String>,
    /// The fills it is measured over: one the market had not yet reached is not among them.
    pub fills: u64,
}

/// What one UTC day's fills came to for a subject, counted when they filled: the realized gain or
/// loss of the lots they closed and the fees they paid in the quote currency. Unrealized is not a
/// day's: it moves with every mark and belongs to the subject's total.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    /// `YYYY-MM-DD`, the UTC date of the fills: the venue's time where it publishes one.
    pub day: String,
    pub fills: u64,
    pub traded_notional: String,
    pub realized: String,
    pub fees: String,
    /// Realized less fees.
    pub closed: String,
}

/// One subject: a desk's strategy on one instrument of one venue. Money is an exact decimal in
/// the instrument's quote currency. A figure that cannot be made is `None`, never zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Performance {
    pub desk: String,
    pub strategy: Option<String>,
    pub venue: String,
    /// The venue's symbol, as the orders name it.
    pub instrument: String,
    pub identity: Option<String>,
    pub quote_currency: Option<String>,
    pub fills: u64,
    /// Closing fills that realized a gain, and a loss.
    pub wins: u64,
    pub losses: u64,
    pub position: String,
    pub traded_notional: String,
    pub realized: String,
    pub unrealized: Option<String>,
    /// Fees charged in the quote currency. Fees in another asset are named in `fees_excluded`.
    pub fees: String,
    pub fees_excluded: Vec<String>,
    /// Realized plus unrealized less fees.
    pub net: Option<String>,
    pub peak_net: Option<String>,
    pub drawdown: Option<String>,
    pub arrival_cost: Option<String>,
    pub arrival_cost_bps: Option<String>,
    pub markouts: Vec<Markout>,
    /// Each day the subject filled on, oldest first. `None` from a writer that reports no days.
    pub days: Option<Vec<Day>>,
    /// The largest day's share of the subject's closed result, by size: `|largest day| / sum of
    /// |each day|`, from 0 to 1. Near 1, the result is one day's (BL-IS-015's single-day check).
    /// `None` without days or when every day closed at zero.
    pub largest_day_share: Option<String>,
    /// The closed result with the largest day taken out.
    pub closed_without_largest_day: Option<String>,
    /// The control stream folded, and the last position of it this entry reflects.
    pub source: String,
    pub through: u64,
    /// The record's time this entry was concluded at, UTC nanoseconds.
    pub at_ns: i128,
}

/// Why an entry is not a performance record. The console lists it as unreadable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused(pub &'static str);

/// The entry as one line of JSON. Integers as decimal strings, like the console's tables.
#[must_use]
pub fn encode(p: &Performance) -> Vec<u8> {
    let markouts: Vec<Value> = p
        .markouts
        .iter()
        .map(|m| json!({ "horizon_s": m.horizon_s, "bps": m.bps, "fills": m.fills }))
        .collect();
    let days: Option<Vec<Value>> = p.days.as_ref().map(|days| {
        days.iter()
            .map(|d| {
                json!({
                    "day": d.day, "fills": d.fills, "traded_notional": d.traded_notional,
                    "realized": d.realized, "fees": d.fees, "closed": d.closed,
                })
            })
            .collect()
    });
    let value = json!({
        "format": PERFORMANCE_FORMAT,
        "desk": p.desk, "strategy": p.strategy, "venue": p.venue, "instrument": p.instrument,
        "identity": p.identity, "quote_currency": p.quote_currency,
        "fills": p.fills, "wins": p.wins, "losses": p.losses,
        "position": p.position, "traded_notional": p.traded_notional,
        "realized": p.realized, "unrealized": p.unrealized,
        "fees": p.fees, "fees_excluded": p.fees_excluded,
        "net": p.net, "peak_net": p.peak_net, "drawdown": p.drawdown,
        "arrival_cost": p.arrival_cost, "arrival_cost_bps": p.arrival_cost_bps,
        "markouts": markouts,
        "days": days, "largest_day_share": p.largest_day_share,
        "closed_without_largest_day": p.closed_without_largest_day,
        "source": p.source, "through": p.through.to_string(), "at_ns": p.at_ns.to_string(),
    });
    value.to_string().into_bytes()
}

/// Accepts exactly what `encode` writes: every field present, names and figures well formed. The
/// days and the two figures drawn from them may be absent, from a writer that predates them.
///
/// # Errors
/// `Refused` naming the first field that is missing or malformed.
pub fn decode(payload: &[u8]) -> Result<Performance, Refused> {
    let value: Value = serde_json::from_slice(payload).map_err(|_| Refused("not JSON"))?;
    let o = value.as_object().ok_or(Refused("not an object"))?;
    if o.get("format").and_then(Value::as_u64) != Some(PERFORMANCE_FORMAT) {
        return Err(Refused("format"));
    }
    Ok(Performance {
        desk: named(o, "desk")?,
        strategy: optional_text(o, "strategy")?,
        venue: named(o, "venue")?,
        instrument: named(o, "instrument")?,
        identity: optional_text(o, "identity")?,
        quote_currency: optional_text(o, "quote_currency")?,
        fills: count(o, "fills")?,
        wins: count(o, "wins")?,
        losses: count(o, "losses")?,
        position: required(o, "position")?,
        traded_notional: required(o, "traded_notional")?,
        realized: required(o, "realized")?,
        unrealized: figure(o, "unrealized")?,
        fees: required(o, "fees")?,
        fees_excluded: texts(o, "fees_excluded")?,
        net: figure(o, "net")?,
        peak_net: figure(o, "peak_net")?,
        drawdown: figure(o, "drawdown")?,
        arrival_cost: figure(o, "arrival_cost")?,
        arrival_cost_bps: figure(o, "arrival_cost_bps")?,
        markouts: markouts(o)?,
        days: days(o)?,
        largest_day_share: absent_or_figure(o, "largest_day_share")?,
        closed_without_largest_day: absent_or_figure(o, "closed_without_largest_day")?,
        source: named(o, "source")?,
        through: digits(o, "through")?,
        at_ns: text(o, "at_ns")?.parse::<i128>().map_err(|_| Refused("at_ns"))?,
    })
}

fn markouts(o: &Map<String, Value>) -> Result<Vec<Markout>, Refused> {
    let listed = o.get("markouts").and_then(Value::as_array).ok_or(Refused("markouts"))?;
    listed
        .iter()
        .map(|m| {
            let m = m.as_object().ok_or(Refused("markouts"))?;
            Ok(Markout {
                horizon_s: count(m, "horizon_s")?,
                bps: figure(m, "bps")?,
                fills: count(m, "fills")?,
            })
        })
        .collect()
}

fn days(o: &Map<String, Value>) -> Result<Option<Vec<Day>>, Refused> {
    let listed = match o.get("days") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Array(listed)) => listed,
        Some(_) => return Err(Refused("days")),
    };
    listed
        .iter()
        .map(|d| {
            let d = d.as_object().ok_or(Refused("days"))?;
            let day = text(d, "day").map_err(|_| Refused("days"))?;
            if !is_utc_date(&day) {
                return Err(Refused("days"));
            }
            Ok(Day {
                day,
                fills: count(d, "fills")?,
                traded_notional: required(d, "traded_notional")?,
                realized: required(d, "realized")?,
                fees: required(d, "fees")?,
                closed: required(d, "closed")?,
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

/// `YYYY-MM-DD` with digits where the digits go. The calendar is the writer's to get right.
fn is_utc_date(day: &str) -> bool {
    let bytes = day.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        })
}

fn absent_or_figure(
    o: &Map<String, Value>,
    field: &'static str,
) -> Result<Option<String>, Refused> {
    if o.contains_key(field) { figure(o, field) } else { Ok(None) }
}

fn text(o: &Map<String, Value>, field: &'static str) -> Result<String, Refused> {
    o.get(field).and_then(Value::as_str).map(str::to_string).ok_or(Refused(field))
}

fn named(o: &Map<String, Value>, field: &'static str) -> Result<String, Refused> {
    text(o, field).and_then(|t| if t.is_empty() { Err(Refused(field)) } else { Ok(t) })
}

fn optional_text(o: &Map<String, Value>, field: &'static str) -> Result<Option<String>, Refused> {
    match o.get(field) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) if !raw.is_empty() => Ok(Some(raw.clone())),
        _ => Err(Refused(field)),
    }
}

fn texts(o: &Map<String, Value>, field: &'static str) -> Result<Vec<String>, Refused> {
    let listed = o.get(field).and_then(Value::as_array).ok_or(Refused(field))?;
    listed.iter().map(|v| v.as_str().map(str::to_string).ok_or(Refused(field))).collect()
}

fn count(o: &Map<String, Value>, field: &'static str) -> Result<u64, Refused> {
    o.get(field).and_then(Value::as_u64).ok_or(Refused(field))
}

fn digits(o: &Map<String, Value>, field: &'static str) -> Result<u64, Refused> {
    text(o, field)?.parse::<u64>().map_err(|_| Refused(field))
}

fn required(o: &Map<String, Value>, field: &'static str) -> Result<String, Refused> {
    figure(o, field)?.ok_or(Refused(field))
}

/// An exact decimal written out, or `null` where none could be made.
fn figure(o: &Map<String, Value>, field: &'static str) -> Result<Option<String>, Refused> {
    match o.get(field) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) if crate::detection::is_decimal(raw) => Ok(Some(raw.clone())),
        _ => Err(Refused(field)),
    }
}

#[cfg(test)]
#[path = "../tests/unit/performance_tests.rs"]
mod tests;
