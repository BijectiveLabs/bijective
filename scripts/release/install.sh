#!/bin/sh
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

# Installs a Bijective release for the user running it, with no root and no build:
#   curl -fsSL https://github.com/BijectiveLabs/bijective/releases/latest/download/install.sh | sh
# 1. refuses a host that cannot bound a strategy run (not Linux) or an architecture with no
#    artefact, and names the fix,
# 2. downloads the artefact for this architecture and its SHA-256 digest from the release,
# 3. refuses an artefact whose digest differs, then unpacks it and verifies every file against
#    the manifest it carries (bijective-deploy verify-artefact), all before anything is installed,
# 4. moves it to <prefix>/lib/bijective/<version> and links each program into <prefix>/bin.
# A failed step installs nothing: no program, no link, no version directory. Running it again for the same version replaces that
# version, so it also repairs an installation. A file in <prefix>/bin that is not a link into
# <prefix>/lib/bijective is never replaced.
# Environment: BIJECTIVE_VERSION (default: the release this script was published with),
# BIJECTIVE_PREFIX (default ~/.local), BIJECTIVE_RELEASES (default the platform's GitHub releases,
# https or file only). Exit codes: 0 installed, 1 refused or failed.

set -eu

PUBLISHED_VERSION="@VERSION@"
RELEASES="${BIJECTIVE_RELEASES:-https://github.com/BijectiveLabs/bijective/releases/download}"
PREFIX="${BIJECTIVE_PREFIX:-${HOME}/.local}"
INSTALLATION="https://docs.bijectivelabs.dev/bijective/getting_started/installation"

say() { printf 'bijective install: %s\n' "$*"; }
refuse() { say "$*" >&2; exit 1; }

host_fits() {
    case "$(uname -s)" in
        Linux) ;;
        Darwin) refuse "this is macOS. A strategy run is bounded with Linux cgroup v2 and namespaces, \
which macOS does not have. Run this inside a Linux virtual machine: brew install lima, limactl \
start, then lima opens a shell where it runs. See ${INSTALLATION}" ;;
        MINGW* | MSYS* | CYGWIN*) refuse "this is Windows. A strategy run is bounded with Linux \
cgroup v2 and namespaces, which Windows does not have. Run this inside WSL 2: wsl --install -d \
Ubuntu, then run it in Ubuntu. See ${INSTALLATION}" ;;
        *) refuse "this is $(uname -s). Run this on Linux. See ${INSTALLATION}" ;;
    esac
    for tool in curl tar sha256sum mktemp; do
        command -v "$tool" >/dev/null 2>&1 || refuse "${tool} is not on PATH and this needs it"
    done
}

architecture() {
    case "$(uname -m)" in
        x86_64 | amd64) echo x86_64 ;;
        aarch64 | arm64) echo aarch64 ;;
        *) refuse "no artefact is published for $(uname -m): build from source (${INSTALLATION})" ;;
    esac
}

version() {
    chosen="${BIJECTIVE_VERSION:-$PUBLISHED_VERSION}"
    case "$chosen" in
        *[!0-9.]* | "" | .* | *..* | *.) refuse "no version to install: set BIJECTIVE_VERSION, \
for example BIJECTIVE_VERSION=0.1.2 (this copy names ${chosen})" ;;
    esac
    echo "$chosen"
}

# Downloaded and checked in a staging directory under the prefix, so the final move is a rename
# on one filesystem and a failure never leaves half an installation in place.
fetch_and_verify() {
    url="${RELEASES}/v${VERSION}/${NAME}.tar.gz"
    say "downloading ${url}"
    curl -fsSL --proto '=https,file' -o "${STAGE}/${NAME}.tar.gz" "$url" \
        || refuse "${url} could not be downloaded"
    curl -fsSL --proto '=https,file' -o "${STAGE}/${NAME}.tar.gz.sha256" "${url}.sha256" \
        || refuse "the digest ${url}.sha256 could not be downloaded"
    (cd "$STAGE" && sha256sum -c --status "${NAME}.tar.gz.sha256") \
        || refuse "${NAME}.tar.gz does not match its published SHA-256 digest. Nothing was installed"
    tar -xzf "${STAGE}/${NAME}.tar.gz" -C "$STAGE" \
        || refuse "${NAME}.tar.gz could not be unpacked. Nothing was installed"
    verified="$("${STAGE}/${NAME}/bin/bijective-deploy" verify-artefact "${STAGE}/${NAME}" 2>&1)" \
        || refuse "the unpacked release does not match its manifest: ${verified}"
    say "bijective-deploy verify-artefact: ${verified#PASS  }"
}

# Every link is checked before any is made, so a refusal leaves bin/ as it was.
links_are_free() {
    for program in "${STAGE}/${NAME}/bin/"*; do
        target="${PREFIX}/bin/$(basename "$program")"
        if [ -e "$target" ] || [ -L "$target" ]; then
            case "$(readlink "$target" 2>/dev/null || true)" in
                "${LIBRARY}"/*) ;;
                *) refuse "${target} exists and is not a Bijective link. Nothing was installed. Move it, or set BIJECTIVE_PREFIX" ;;
            esac
        fi
    done
}

install_release() {
    mkdir -p "${PREFIX}/bin"
    rm -rf "${LIBRARY}/${VERSION}.previous"
    if [ -d "${LIBRARY}/${VERSION}" ]; then
        mv "${LIBRARY}/${VERSION}" "${LIBRARY}/${VERSION}.previous"
    fi
    mv "${STAGE}/${NAME}" "${LIBRARY}/${VERSION}"
    rm -rf "${LIBRARY}/${VERSION}.previous"
    for program in "${LIBRARY}/${VERSION}/bin/"*; do
        ln -sfn "$program" "${PREFIX}/bin/$(basename "$program")"
    done
}

host_fits
VERSION="$(version)"
NAME="bijective-${VERSION}-linux-$(architecture)"
LIBRARY="${PREFIX}/lib/bijective"
mkdir -p "$LIBRARY"
STAGE="$(mktemp -d "${LIBRARY}/.staging.XXXXXX")"
# The library directory goes too when this run made it and nothing else is in it.
trap 'rm -rf "$STAGE"; rmdir "$LIBRARY" 2>/dev/null || true' EXIT

fetch_and_verify
links_are_free
install_release

say "installed ${VERSION} in ${LIBRARY}/${VERSION}, programs linked in ${PREFIX}/bin"
command -v python3 >/dev/null 2>&1 \
    || say "python3 is not on PATH: Python strategies need it (on Ubuntu: sudo apt install python3)"
case ":${PATH}:" in
    *":${PREFIX}/bin:"*) ;;
    *) say "${PREFIX}/bin is not on PATH: export PATH=\"${PREFIX}/bin:\$PATH\"" ;;
esac
say "next: bijective-backtest --new alpha.py, then bijective-backtest alpha.py"
