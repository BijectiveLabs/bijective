#!/usr/bin/env bash
# -------------------------------------------------------------------------------------------------
#  SPDX-License-Identifier: Apache-2.0
#  Copyright 2026 Bijective Labs
#  https://bijectivelabs.dev
#
#  Licensed under the Apache License, Version 2.0 (the "License");
#  you may not use this file except in compliance with the License.
#  You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0
#
#  Unless required by applicable law or agreed to in writing, software
#  distributed under the License is distributed on an "AS IS" BASIS,
#  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
#  See the License for the specific language governing permissions and
#  limitations under the License.
# -------------------------------------------------------------------------------------------------

# Reads a venue's arrival rate off a market this node recorded.
# Usage: ./scripts/measure/arrivals.sh <store-root> <market-stream> [queue-bound]
# Exit codes: 0 measured, 1 it could not be.

set -uo pipefail

CORE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

say() { printf '%s\n' "$*"; }

if [ "$#" -lt 2 ]; then
    say "usage: ${0##*/} <store-root> <market-stream> [queue-bound]"
    exit 1
fi

command -v cargo >/dev/null 2>&1 || { say "FAIL  no cargo on PATH"; exit 1; }
if ! out="$(cd "${CORE}/crates/strategy_engine" && cargo build --quiet --offline --examples 2>&1)"; then
    say "FAIL  the examples did not build"
    printf '%s\n' "$out" | tail -3
    exit 1
fi

exec "${CORE}/target/debug/examples/measure_arrivals" "$@"
