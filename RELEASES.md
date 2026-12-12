# Releases

Each release records its version, what changed, and any action an operator must take before or
after upgrading. A release is published from a version tag by `.github/workflows/release.yml`: a
GitHub release with the artefact, its SHA-256 digest and the strategy library, and the node image
at `ghcr.io/bijectivelabs/bijective`. Verify an artefact before installing it with
[Verify a release before installing it](docs/how_to/verify_a_release.md).

## 0.1.4

Nothing in the event store or the shipped deployment manifest changes from 0.1.3.

- Licensing and supply chain: applied the 15-line Apache-2.0 SPDX header across all 594 open-source
  files, updated `serde` (`1.0.230`) and `serde_json` (`1.0.157`), and regenerated
  `THIRD_PARTY_LICENSES.md` and `scripts/ci/licence_attestation.tsv`.
- Security and testing: `bijective-secrets-broker` now reads salt bytes directly from
  `/dev/urandom`, resolving CodeQL alerts; `codecov.yml` enforces 80% patch coverage on changed
  lines; and unit test coverage expanded across `strategy_engine`, `evaluation`, `archive`,
  `registry`, and `bijective-venue-socket` with inline unit tests moved under `tests/unit/`.
- Documentation and portal: added domain engine concept pages (`docs/concepts/`), `BENCHMARKING.md`,
  D2 architecture diagrams, simplified venue status tables (`Venue` and `Status` badges with
  Hyperliquid and Polymarket marked `Beta`), SEO metadata (`llms.txt`, `robots.txt`, OpenGraph and
  JSON-LD), and a live repository status badge in the documentation navbar.

## 0.1.3

Before upgrading: the shipped manifest's data engine now reads its venue profile from
`/etc/bijective/profiles/${BIJECTIVE_VENUE}.json`, the path the venue check already used. A node
that runs the data engine from the shipped units needs its profile there. A node whose manifest
names `--profile` itself is unaffected. Nothing in the event store changes: format 2 stays.

- Strategy performance per day. The performance format carries each UTC day's fills, realized,
  fees and closed result, the largest day's share of the closed result and the result without that
  day, within format 1: an entry without them still reads. The console lists the days in a new
  `strategy-days` table and adds the two figures to `strategy-performance`. The Bijective Pro
  console shows the days, and arrival cost by venue and UTC hour as a heatmap. Its status bar and
  Control window now write times in the browser's locale, as its panes already did, still in UTC.
- One command installs a release:
  `curl -fsSL https://github.com/BijectiveLabs/bijective/releases/latest/download/install.sh | sh`.
  It installs for the user with no root and no build, refuses an archive that differs from its
  digest or its manifest before anything is installed, and links the programs into `~/.local/bin`
  ([installation](docs/getting_started/installation.md#on-your-computer)). The release publishes
  it with build provenance.
- A node runs in containers. The strategy engine's service starts behind an entry step that hands it
  a cgroup subtree and then drops every privilege, so client strategies run bounded in a container
  ([containers](docs/concepts/deployment.md#containers)). The image carries Python, the strategy
  library and the operator CLI. `scripts/verify/container.sh` and the CI `container` job run a
  paper node in containers on every change.
- The shipped manifest's data engine starts. It named no `--profile`, which the data engine requires,
  so the shipped unit and service refused at start. It now reads
  `/etc/bijective/profiles/${BIJECTIVE_VENUE}.json`, the path the venue check already used. The
  strategy engine is given `--python-path /opt/bijective/lib/python`.
- Readiness names why a venue link did not open: the host name did not resolve, the connection was
  refused, nothing answered, TLS failed or the upgrade failed. It said only `link Disconnected`.
- Ending a run ends every process in its cgroup (`cgroup.kill`), including one that left the run's
  process group, and no longer depends on `kill(1)`, which the image does not hold.

## 0.1.2

- A stale market refuses market orders too. A market order on a flat book was placed on a mark of
  any age, because the stale-figures check reads the age of held positions and a flat book holds
  none. Every order now needs a mark within the freshness bound (decision 0010, amended). A strategy
  that sends market orders on an instrument the node has no current market for is refused where it
  was placed before.
- The event store tells a damaged length from a torn tail. A length field damaged to run past the
  end of a segment read as a torn tail, so the segment verified clean and the entries after it were
  dropped from reads and from recovery. It is now `Corrupt` (`PayloadLengthDamaged`). A sealed
  segment is held to its manifest, so one cut short at an entry boundary is `Corrupt`
  (`ManifestMismatch`). The restore drill proves both refusals at fixed offsets.
- The supervisor refuses a subtree it cannot move a run into. Its probe wrote nothing to
  `cgroup.procs`, which passes wherever the file opens. Moving a process also needs write access
  to the common ancestor, which a `su` or `ssh` session under systemd lacks, and every run then
  ended with exit 111 and no reason. The probe now moves a process in, as a run is moved.
- Release provenance. The release workflow signs build provenance for the archive and the strategy
  library before it publishes them, checked with `gh attestation verify`
  ([verify a release](docs/how_to/verify_a_release.md)). Issue forms and a code owners file are
  added to the repository.
- Dependencies with published vulnerabilities are updated, and a new gate, `Dependency advisories`,
  refuses a lock that holds one. `rustls` 0.23.46, `rustls-webpki` 0.103.17, `webpki-root-certs`
  1.0.12, `url` 2.5.9, `ctutils` 0.4.8, `tokio` 1.54.1, `parquet` 60.2.0, and `k256` 0.14 for
  Hyperliquid and Polymarket signing, which leaves `crypto-bigint` 0.5 and its timing advisory.
  Signatures are byte for byte the same: the Polymarket reference vectors pass.
- Event store format 2 (decision 0021): each entry header carries a check over its marker, length
  and position, so a damaged length is refused (`HeaderCheck`) wherever it lies, with or without its
  payload. Format 1 segments are still read. A stream moves to format 2 at its next segment: the
  active format 1 segment is sealed as it stands.
- The strategy library on PyPI: `pip install bijective-strategy`. The release workflow publishes it
  by trusted publishing, so no upload token is stored, and still attaches it to the release.
- An artefact for Arm. Releases publish `bijective-<version>-linux-aarch64` beside the `x86_64`
  one, each built natively, so a Mac with Apple silicon runs a release in its Linux virtual machine
  without a build.
- A first command on Windows or macOS names the fix. `bijective-backtest` and `bijective-paper`
  refuse to start on a computer without Linux cgroup v2 and say how to get a Linux there (WSL 2 on
  Windows, a Lima virtual machine on macOS), instead of failing later on a symptom such as a
  missing `python3` ([installation](docs/getting_started/installation.md#on-your-computer),
  decision 0022).
- Code scanning and coverage. CodeQL scans the Rust crates, the Python packages and the workflows on
  every push and weekly, and the Rust test suite's line coverage is reported to Codecov.


Operator action: an upgraded store cannot be opened by 0.1.1 or earlier, which refuses a format 2
segment as an unknown version. Back up the store before upgrading if a downgrade may be needed.
Otherwise none. A store that verified clean before and holds no such damage verifies clean now. Run
`bijective-deploy restore-drill` on the latest backup to confirm.

## 0.1.1

- An MCP server for research agents (decision 0020): `bijective-mcp` lets an AI agent write, run
  and judge strategies through the research programs, read-only unless the operator allows
  backtests, with no route to an order ([connect a research agent](docs/how_to/connect_a_research_agent.md)).
- The artefact carries every program its documentation uses: the console, the operator command
  line (`bijective`), the keystore tool (`bijective-secrets`), the deployment kit (`bijective-deploy`)
  and `bijective-mcp`, beside the programs 0.1.0 carried.
- Documentation site at https://docs.bijectivelabs.dev/bijective/, built from `docs/` in the same
  commit as the source it describes.

Operator action: install the units generated from the 0.1.1 manifest, as for any release
([install a node and bring it up](docs/how_to/install_and_start_a_node.md)). The store and the
configuration carry over unchanged.

## 0.1.0

The first release. Interfaces, formats and flags may change in a later 0.x release, and each such
change will be stated here with the action it needs.

What it contains is listed in the [README status](README.md#status) and the
[roadmap](ROADMAP.md). In short: the event store and deterministic replay, risk limits at six
scope levels with a mandatory clearance for every order, adapters for Bybit, Alpaca, Hyperliquid and
Polymarket, paper and backtest runs on simulated venues through the live order path, the strategy
sandbox, the operator console and the deployment kit.

Assets:

- `bijective-0.1.0-linux-x86_64.tar.gz` and its `.sha256`: the programs, the generated units and the
  strategy library, with a recorded digest of every file.
- `bijective_strategy-0.1.0` wheel and source archive: the Python strategy library, standard library
  only.
- `ghcr.io/bijectivelabs/bijective:0.1.0`: the node image.

Operator action: none, this is the first release.
