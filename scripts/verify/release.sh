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

# Assembles a release and verifies it with the code that will verify it on an operator's host (runbook 01).
# A changed byte, a file added after the cut and a listed file gone are each refused. The artefact carries the Python protocol library.
# Exit codes: 0 the release path holds, 1 it does not.

set -uo pipefail

CORE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT

status=0
say() { printf '%s\n' "$*"; }
fail() { say "FAIL  $*"; status=1; }

command -v cargo >/dev/null 2>&1 || { say "FAIL  no cargo on PATH, so the release path is UNVERIFIED"; exit 1; }

# Every crate whose program the artefact carries (scripts/release/assemble.sh).
for target in crates/deployment crates/strategy_engine crates/evaluation crates/control_engine \
    crates/data_engine crates/venue_assurance crates/console crates/cli crates/secrets_broker crates/mcp; do
    if ! out="$(cd "${CORE}/${target}" && cargo build --quiet --offline 2>&1)"; then
        say "FAIL  ${target} did not build"
        printf '%s\n' "$out" | tail -3
        exit 1
    fi
done

DEPLOY="${CORE}/target/debug/bijective-deploy"
[ -x "$DEPLOY" ] || { say "FAIL  ${DEPLOY} is missing after a successful build"; exit 1; }

VERSION="$(python3 -c "
import json
print(json.load(open('${CORE}/crates/deployment/deployment.json'))['platform_version'])
")"

# Assembled by the script the release workflow runs, so this drill verifies the tree that ships.
ART="${WORK}/artefact"
recorded="$(bash "${CORE}/scripts/release/assemble.sh" debug "$ART" 2>&1)"
if printf '%s' "$recorded" | grep -qE '^recorded [0-9]+ file\(s\)'; then
    say "PASS  ${recorded}"
else
    fail "the artefact could not be recorded: ${recorded}"
    exit 1
fi

if [ -f "${ART}/lib/python/bijective_strategy/__init__.py" ] \
    && grep -q 'lib/python/bijective_strategy/__init__.py' "${ART}/CHECKSUMS.json"; then
    say "PASS  the release carries the Python library, and the manifest names it"
else
    fail "a Python strategy could not import anything from this release"
fi

if out="$("$DEPLOY" verify-artefact "$ART" 2>&1)" && printf '%s' "$out" | grep -q '^PASS'; then
    say "PASS  ${out#PASS  }"
else
    fail "the recorder and the verifier disagree: ${out}"
fi

# The installer as the release workflow publishes it (the version written in), installing this
# artefact from a release directory laid out as the published one: archive, digest, version path.
NAME="bijective-${VERSION}-linux-$(uname -m)"
RELEASES="${WORK}/releases"
mkdir -p "${RELEASES}/v${VERSION}"
cp -r "$ART" "${WORK}/${NAME}"
tar -C "$WORK" -czf "${RELEASES}/v${VERSION}/${NAME}.tar.gz" "$NAME"
(cd "${RELEASES}/v${VERSION}" && sha256sum "${NAME}.tar.gz" > "${NAME}.tar.gz.sha256")
sed "s/@VERSION@/${VERSION}/" "${CORE}/scripts/release/install.sh" > "${WORK}/install.sh"

install_into() { # <prefix> [releases]
    BIJECTIVE_RELEASES="file://${2:-$RELEASES}" BIJECTIVE_PREFIX="$1" sh "${WORK}/install.sh" 2>&1
}

PREFIX="${WORK}/prefix"
if out="$(install_into "$PREFIX")" \
    && [ "$(readlink "${PREFIX}/bin/bijective-backtest")" = "${PREFIX}/lib/bijective/${VERSION}/bin/bijective-backtest" ]; then
    say "PASS  the installer verified the release and linked its programs into a prefix, with no root"
else
    fail "the installer did not install the release: $(printf '%s' "$out" | tail -2)"
fi
mkdir -p "${WORK}/first"
if (cd "${WORK}/first" && "${PREFIX}/bin/bijective-backtest" --new alpha.py >/dev/null 2>&1) \
    && [ -x "${WORK}/first/alpha.py" ]; then
    say "PASS  a linked program finds the Python library of its release"
else
    fail "bijective-backtest --new alpha.py did not write a strategy through the installed link"
fi
if out="$(install_into "$PREFIX")"; then
    say "PASS  installing the same version again replaces it, so the installer also repairs"
else
    fail "a second install of the same version failed: $(printf '%s' "$out" | tail -1)"
fi

cp -r "$RELEASES" "${WORK}/tampered"
printf 'x' >> "${WORK}/tampered/v${VERSION}/${NAME}.tar.gz"
out="$(install_into "${WORK}/prefix-tampered" "${WORK}/tampered")"
if printf '%s' "$out" | grep -q 'does not match its published SHA-256' \
    && [ ! -e "${WORK}/prefix-tampered/lib/bijective" ] && [ ! -e "${WORK}/prefix-tampered/bin" ]; then
    say "PASS  an archive that differs from its digest is refused and nothing is installed"
else
    fail "a tampered archive was not refused cleanly: $(printf '%s' "$out" | tail -1)"
fi

mkdir -p "${WORK}/prefix-taken/bin"
printf 'another program\n' > "${WORK}/prefix-taken/bin/bijective"
out="$(install_into "${WORK}/prefix-taken")"
if printf '%s' "$out" | grep -q 'is not a Bijective link' \
    && [ "$(cat "${WORK}/prefix-taken/bin/bijective")" = "another program" ] \
    && [ ! -e "${WORK}/prefix-taken/lib/bijective/${VERSION}" ]; then
    say "PASS  a file another program owns in the prefix is left alone, and the install is refused"
else
    fail "the installer replaced or ignored a file it does not own: $(printf '%s' "$out" | tail -1)"
fi

if out="$(BIJECTIVE_PREFIX="${WORK}/prefix-unset" sh "${CORE}/scripts/release/install.sh" 2>&1)"; then
    fail "the unpublished installer ran with no version named"
elif printf '%s' "$out" | grep -q 'set BIJECTIVE_VERSION'; then
    say "PASS  the installer as checked in names no version and asks for one"
else
    fail "the unpublished installer failed for another reason: $(printf '%s' "$out" | tail -1)"
fi

refused_for() { # <what> <expected fragment>
    local what="$1" fragment="$2" out
    out="$("$DEPLOY" verify-artefact "$ART" 2>&1)"
    if printf '%s' "$out" | grep -q "$fragment"; then
        say "PASS  ${what}"
    else
        fail "${what} - it was not: ${out}"
    fi
}

printf 'x' >> "${ART}/bin/bijective-operational-host"
refused_for "a changed byte is refused before anything is unpacked" "hashes to"
"$DEPLOY" record "$ART" "$VERSION" >/dev/null 2>&1

printf 'anything\n' > "${ART}/lib/python/added-later.py"
refused_for "a file added after the release was cut is refused" "is in the artefact and not in the manifest"
rm -f "${ART}/lib/python/added-later.py"

rm -f "${ART}/bin/bijective-operational-host"
refused_for "a file listed and missing is refused, not passed over" "is listed and absent"

if [ "$status" = 0 ]; then
    say "PASS  a release can be assembled, recorded, and refused when it differs"
fi
exit "$status"
