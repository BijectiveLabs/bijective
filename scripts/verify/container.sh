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

# A paper node in containers, from the composition `bijective-deploy compose` prints for the shipped
# manifest and one override that supplies what the composition does not carry: the configuration,
# the venue profile, the operators, the strategy, and a data engine reading a live public market.
# The fixtures reach the containers through a volume filled from a tar on standard input, so
# nothing on the host is bind mounted and the client need not see a host path.
# Proves, on the live public market the operator names (this drill needs the network):
#   1. the image builds, and holds Python and the strategy library,
#   2. the data, control, strategy and operational programs each report ready in their container,
#   3. a Python strategy runs in the image, bounded in the cgroup subtree the entry step hands over,
#      and the paper control engine fills its proposal and tells it so,
#   4. a container without the capability to hand over a subtree is refused with the fix,
#   5. a venue that cannot be reached is named in the data engine's readiness.
# The venue and its endpoints are named by the operator, as for scripts/verify/first_run.sh:
# BIJECTIVE_VENUE, BIJECTIVE_INSTRUMENT, BIJECTIVE_RULES_ENDPOINT, BIJECTIVE_STREAM_ENDPOINT, and
# BIJECTIVE_SETTLES_IN for a venue whose rules name no settlement currency.
# BIJECTIVE_DOCKER names the client (default `docker`). Exit codes: 0 every step passed, 1 otherwise.
# Without them, or without Docker and Compose, it says NOT VERIFIED and exits 1: an unrun drill
# proves nothing.

set -uo pipefail

CORE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DOCKER="${BIJECTIVE_DOCKER:-docker}"
WORK="$(mktemp -d)"
PROJECT="bijective-drill-$$"
IMAGE="bijective:drill"
READY_SECONDS=120
FILL_SECONDS=120

status=0
say() { printf '%s\n' "$*"; }
fail() { say "FAIL  $*"; status=1; }

compose() { (cd "$WORK" && "$DOCKER" compose -p "$PROJECT" -f compose.yml -f override.yml "$@"); }

started=0
fixtures_made=0
teardown() {
    if [ "$started" = 1 ]; then
        compose --profile operational down --volumes --remove-orphans >/dev/null 2>&1
    fi
    if [ "$fixtures_made" = 1 ]; then
        "$DOCKER" volume rm "${PROJECT}-etc" >/dev/null 2>&1
    fi
    rm -rf "$WORK"
}
trap teardown EXIT

for name in BIJECTIVE_VENUE BIJECTIVE_INSTRUMENT BIJECTIVE_RULES_ENDPOINT BIJECTIVE_STREAM_ENDPOINT; do
    if [ -z "${!name:-}" ]; then
        say "NOT VERIFIED  ${name} is not set. This drill names no venue and guesses no endpoint"
        exit 1
    fi
done
VENUE="$BIJECTIVE_VENUE"
SYMBOL="$BIJECTIVE_INSTRUMENT"
if ! "$DOCKER" info >/dev/null 2>&1 || ! "$DOCKER" compose version >/dev/null 2>&1; then
    say "NOT VERIFIED  no Docker daemon or no Compose plugin reachable through ${DOCKER}"
    exit 1
fi

for target in "-p bijective-deployment --bin bijective-deploy" \
    "-p bijective-venue-assurance --bin bijective-profile" \
    "-p bijective-control-engine --example read_control_stream" \
    "-p bijective-strategy-engine --example read_proposals"; do
    # shellcheck disable=SC2086
    if ! out="$(cd "$CORE" && cargo build --quiet --offline $target 2>&1)"; then
        say "FAIL  ${target} did not build"; printf '%s\n' "$out" | tail -3; exit 1
    fi
done
DEPLOY="${CORE}/target/debug/bijective-deploy"
EXAMPLES="${CORE}/target/debug/examples"

# 1: the image, from the tree as it stands. A tar context, so the client need not see this path.
built_at=$(date +%s)
if ! tar -C "$CORE" --exclude=./target --exclude=./.git --exclude=./graphify-out \
        --exclude=./.serena --exclude='./.env*' -c . \
        | "$DOCKER" build -q -t "$IMAGE" - >"${WORK}/build.log" 2>&1; then
    fail "the image did not build"; tail -5 "${WORK}/build.log" | sed 's/^/      /'; exit 1
fi
size=$("$DOCKER" image inspect -f '{{.Size}}' "$IMAGE")
say "PASS  the image built in $(( $(date +%s) - built_at )) s, $(( size / 1000000 )) MB"
if "$DOCKER" run --rm --entrypoint python3 "$IMAGE" -I -c \
        'import sys; sys.path.insert(0, "/opt/bijective/lib/python"); import bijective_strategy' \
        >/dev/null 2>&1; then
    say "PASS  the image runs Python and imports bijective_strategy from /opt/bijective/lib/python"
else
    fail "the image cannot import bijective_strategy with its own Python"
fi

# 4: fail closed. The entry step without the capability it needs refuses and names the fix.
refusal="$("$DOCKER" run --rm --user 0 --cgroupns=private --cap-drop ALL \
    --entrypoint /opt/bijective/bin/bijective-cgroup-delegate "$IMAGE" /bin/true 2>&1)"
code=$?
if [ "$code" = 111 ] && printf '%s' "$refusal" | grep -q 'cap_add SYS_ADMIN'; then
    say "PASS  without the capability to hand over a subtree the entry step refuses and names the fix"
else
    fail "the entry step did not refuse as it should (exit ${code}): ${refusal}"
fi

# The profile and a starter configuration drafted from the venue's published rules, as a first run
# drafts them, with the profile placed where the containers read it.
settles=()
[ -n "${BIJECTIVE_SETTLES_IN:-}" ] && settles=(--settles-in "$BIJECTIVE_SETTLES_IN")
if ! (cd "$WORK" && "${CORE}/target/debug/bijective-profile" "$VENUE" "$SYMBOL" \
        "$BIJECTIVE_RULES_ENDPOINT" "${settles[@]}" --out setup) >"${WORK}/profile.log" 2>&1; then
    fail "the profile was not drafted: $(tail -1 "${WORK}/profile.log")"; exit 1
fi
cp "${WORK}/setup/profile.json" "${WORK}/profile.json"
python3 - "${WORK}/setup/config.json" "/etc/bijective/profiles/${VENUE}.json" \
    >"${WORK}/config.json" <<'PY'
import json, sys
config = json.load(open(sys.argv[1]))
for access in config["venue_access"]:
    access["profile"] = sys.argv[2]
print(json.dumps(config, indent=2))
PY
INSTRUMENT="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["desks"][0]["instruments"][0])' "${WORK}/config.json")"
DESK="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["desks"][0]["name"])' "${WORK}/config.json")"
# shellcheck source=scripts/verify/drill_fixtures.sh
. "${CORE}/scripts/verify/drill_fixtures.sh"
drill_operators "${WORK}/operators.json"

# Buys across the ask, a few lots above the venue's minimum, read from the rules the session sends.
# A refusal is an answer, not an end: a mark beyond the freshness bound is refused, and on a slow
# host the first books can be. It asks again on a later book, a bounded number of times. When told
# it filled, it proposes under a name that says so: its own output witnesses what reached it.
cat >"${WORK}/strategy.py" <<PY
#!/usr/bin/env python3
from bijective_strategy import Book, OrderUpdate, Venue, events, propose

rules = None
pending = heard = False
attempts = 0
for event in events():
    if isinstance(event, Venue):
        rules = next((r for r in event.instruments if r.instrument == "${INSTRUMENT}"), None)
    elif isinstance(event, Book) and rules and not (pending or heard) and attempts < 30 \
            and event.ask_price:
        pending = True
        attempts += 1
        lot = int(rules.quantity_lot)
        quantity = max(int(rules.minimum_size), lot) * 5
        price = int(event.ask_price) + 100 * int(rules.price_tick)
        propose(desk="${DESK}", instrument=event.instrument, side="buy",
                quantity_scaled=str(quantity), price_scaled=str(price),
                client_id=f"container-buy-{attempts}",
                decided_at_ns=event.received_at_ns or "1")
    elif isinstance(event, OrderUpdate) and event.status in ("refused", "rejected"):
        pending = False
    elif isinstance(event, OrderUpdate) and event.status == "filled" and not heard:
        heard = True
        propose(desk="${DESK}", instrument="${INSTRUMENT}", side="sell", quantity_scaled="1",
                price_scaled="1", client_id="heard-filled", decided_at_ns="2")
PY

cat >"${WORK}/.env" <<ENV
BIJECTIVE_IMAGE=${IMAGE}
BIJECTIVE_VENUE=${VENUE}
BIJECTIVE_RECORDING=/dev/null
BIJECTIVE_STRATEGY=/etc/bijective/strategy.py
BIJECTIVE_MARKET=market-${VENUE}
BIJECTIVE_STAGE=paper
ENV

# What an operator bind mounts read-only from /etc/bijective, carried here in a volume filled
# from a tar on standard input, so the client need not see a host path.
FIXTURES="${PROJECT}-etc"
mkdir -p "${WORK}/etc/profiles"
cp "${WORK}/config.json" "${WORK}/operators.json" "${WORK}/etc/"
cp "${WORK}/profile.json" "${WORK}/etc/profiles/${VENUE}.json"
install -m 0755 "${WORK}/strategy.py" "${WORK}/etc/strategy.py"
# RFC 8032's first test key: the drill registry holds its public half. Public by design.
printf '%s\n' 9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60 >"${WORK}/etc/operator.key"
if ! tar -C "${WORK}/etc" --owner=0 --group=0 -c . | "$DOCKER" run --rm -i --user 0 \
        -v "${FIXTURES}:/etc/bijective" --entrypoint tar "$IMAGE" -x -C /etc/bijective; then
    fail "the fixtures volume could not be filled"; exit 1
fi
fixtures_made=1

cat >"${WORK}/override.yml" <<YAML
services:
  data-engine:
    command: ["--store", "/var/lib/bijective/store", "--readiness", "/run/bijective/data-engine.json",
              "--venue", "${VENUE}", "--profile", "/etc/bijective/profiles/${VENUE}.json",
              "--endpoint", "${BIJECTIVE_STREAM_ENDPOINT}", "--instruments", "${SYMBOL}"]
    volumes:
      - fixtures:/etc/bijective:ro
  control-engine:
    command: ["--mode", "paper", "--operators", "/etc/bijective/operators.json",
              "--config", "/etc/bijective/config.json", "--store", "/var/lib/bijective/store",
              "--readiness", "/run/bijective/control-engine.json"]
    secrets: !reset []
    environment: !reset {}
    volumes:
      - fixtures:/etc/bijective:ro
  strategy-engine:
    volumes:
      - fixtures:/etc/bijective:ro
secrets: !reset {}
volumes:
  fixtures:
    external: true
    name: ${FIXTURES}
YAML

"$DEPLOY" compose "${CORE}/crates/deployment/deployment.json" >"${WORK}/compose.yml"
started=1

# Halted until an operator resumes it, as every node starts. The signed command is the only way.
if ! compose run --rm --no-deps --entrypoint /opt/bijective/bin/bijective control-engine \
        issue --paper /var/lib/bijective/store drill-operator operator /etc/bijective/operator.key \
        resume >"${WORK}/issue.log" 2>&1; then
    fail "the resume command was not issued: $(tail -2 "${WORK}/issue.log")"
fi

if ! compose --profile operational up -d >"${WORK}/up.log" 2>&1; then
    fail "the composition did not start"; tail -5 "${WORK}/up.log" | sed 's/^/      /'; exit 1
fi

readiness() {
    "$DOCKER" run --rm -v "${PROJECT}_run-bijective:/r:ro" --entrypoint cat "$IMAGE" "/r/$1.json" \
        2>/dev/null
}

# 2: ready is read from each program's own readiness document, never from the container state.
for program in data-engine control-engine strategy-engine operational-host; do
    said=""
    for _ in $(seq 1 "$READY_SECONDS"); do
        said="$(readiness "$program")"
        printf '%s' "$said" | grep -q '"health": "ready"' && break
        sleep 1
    done
    if printf '%s' "$said" | grep -q '"health": "ready"'; then
        say "PASS  ${program} is ready in its container"
    else
        fail "${program} was not ready within ${READY_SECONDS} s: $(printf '%s' "$said" | tr -d '\n')"
        compose logs --tail 5 "$program" 2>&1 | sed 's/^/      /'
    fi
done

# 3: the run is bounded where the entry step put it, and its order fills on paper.
limit="$(compose exec -T strategy-engine sh -c \
    'cat /sys/fs/cgroup/bijective/bijective-run-*/memory.max' 2>/dev/null | head -1)"
if [ -n "$limit" ] && [ "$limit" != max ]; then
    say "PASS  the strategy runs in a cgroup of its own under the handed-over subtree (memory.max ${limit})"
else
    fail "no bounded run is under /sys/fs/cgroup/bijective in the strategy container"
fi

control="" asked=""
for _ in $(seq 1 $((FILL_SECONDS / 5))); do
    rm -rf "${WORK}/store"
    # As a tar on standard output, so the client need not see this path either.
    "$DOCKER" cp "${PROJECT}-control-engine-1:/var/lib/bijective/store" - 2>/dev/null \
        | tar -x -C "$WORK" 2>/dev/null
    control="$("${EXAMPLES}/read_control_stream" "${WORK}/store" control-paper 2>/dev/null)"
    asked="$("${EXAMPLES}/read_proposals" "${WORK}/store" proposals-paper 2>/dev/null)"
    printf '%s' "$asked" | grep -q 'heard-filled' && break
    sleep 5
done
order_id="$(printf '%s' "$control" \
    | sed -n 's/.*Intent { decision_id: "container-buy-[0-9]*".*client_id: "\(bl-[a-z0-9-]*\)".*/\1/p' | head -1)"
if [ -n "$order_id" ] && printf '%s' "$control" | grep -q "Filled { client_id: \"${order_id}\""; then
    say "PASS  the paper control engine filled the Python strategy's order (${order_id})"
else
    fail "no fill of the strategy's proposal is on the control stream"
    printf '%s\n' "$control" | grep -E 'Refused|SafeState' | head -3 | sed 's/^/      /'
    compose logs --tail 5 control-engine strategy-engine 2>&1 | sed 's/^/      /'
fi
if printf '%s' "$asked" | grep -q 'heard-filled'; then
    say "PASS  the strategy was told its order filled, and acted on it"
else
    fail "the strategy did not report hearing its fill"
fi

# 5: the cause of a link that cannot open is in the readiness an operator reads.
# Read while it still runs: a program that ends reports its end, not the link.
compose run -d --rm --no-deps data-engine --store /var/lib/bijective/store \
    --readiness /run/bijective/unreachable.json --venue "$VENUE" \
    --profile "/etc/bijective/profiles/${VENUE}.json" --endpoint wss://bijective.invalid/ \
    --instruments "$SYMBOL" --stream-name unreachable --drill-seconds 30 >/dev/null 2>&1
said=""
for _ in $(seq 1 20); do
    said="$(readiness unreachable)"
    printf '%s' "$said" | grep -q 'host name did not resolve' && break
    sleep 1
done
if printf '%s' "$said" | grep -q 'host name did not resolve'; then
    say "PASS  a venue that cannot be reached is named in readiness: the host name did not resolve"
else
    fail "readiness does not say why the link did not open: $(printf '%s' "$said" | tr -d '\n')"
fi

if [ "$status" = 0 ]; then
    say "PASS  a paper node runs in containers from one composition and one override"
fi
exit "$status"
