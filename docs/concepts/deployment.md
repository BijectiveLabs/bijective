# Deployment

The platform is self-hosted. The operator deploys, configures and operates it, and keeps custody of
keys and data.

## One manifest

`crates/deployment/deployment.json` declares everything a node runs: each program's binary,
arguments, start order, memory bound, stop timeout, the paths it may write and the credentials it
receives, plus scheduled checks such as venue assurance.

`bijective-deploy` turns the manifest into init-system units and checks a release:

| Command | Purpose |
|---|---|
| `generate <manifest> <unit-dir>` | Writes units and prints which to enable and which to install stopped. It changes nothing on the host |
| `verify-units <manifest> <unit-dir>` | Regenerates and diffs, so a hand-edited unit is detected |
| `record`, `verify-artefact` | Records a release artefact and verifies it before it is unpacked |
| `status <manifest> <run-dir>` | One readiness answer for the whole node |
| `restore-drill` | Verifies a restore from backup |
| `notices` | Generates the third-party notices |

Unit generation is deterministic: no timestamp, no host name, no map iteration order, so the same
manifest produces the same bytes.

## Program classes

- **Core** programs (data engine, control engine) are enabled and started.
- **Operational** programs are installed stopped. The core starts, ingests and runs without them.
- The **strategy engine** is installed and does not start on boot. Which strategy runs, on which
  market and at which stage is the operator's choice and is given as unit environment:

| Variable | Meaning |
|---|---|
| `BIJECTIVE_CGROUP_ROOT` | The delegated cgroup v2 subtree runs are bounded in |
| `BIJECTIVE_STRATEGY` | The strategy program |
| `BIJECTIVE_MARKET` | The market stream it reads |
| `BIJECTIVE_STAGE` | `paper` or `live`, never left unset |

## Containers

`bijective-deploy compose <manifest>` prints a container composition from the same manifest, so the
units and the composition cannot describe different nodes. Each program is a service running its
manifest binary from one image (`Dockerfile` at the repository root). What the units state is
stated again: a read-only root, no new privileges, no capability, the memory bound, the stop
timeout and the start order. A path a program writes is a named volume shared by the programs that
declare it, and a credential is a file secret mounted where the broker reads it
(`CREDENTIALS_DIRECTORY=/run/secrets`). The core services start by default, and the operational
programs need `--profile operational`.

```text
bijective-deploy compose crates/deployment/deployment.json > compose.yml
docker compose -f compose.yml -f override.yml --profile operational up
```

The composition mounts what a program writes, not what it reads. An override file supplies the
rest as read-only bind mounts under `/etc/bijective`: the configuration, the venue profile at
`/etc/bijective/profiles/<venue>.json`, the operators registry, the keystore for live mode and the
strategy. It also sets what the manifest leaves to the operator (`BIJECTIVE_VENUE`,
`BIJECTIVE_STRATEGY`, `BIJECTIVE_MARKET`, `BIJECTIVE_STAGE`) and, for a live market, the data
engine's `--endpoint` and `--instruments` in place of the shipped `--recording`.
`scripts/verify/container.sh` writes a complete one for a paper node, on the public market named
by `BIJECTIVE_VENUE`, `BIJECTIVE_INSTRUMENT`, `BIJECTIVE_RULES_ENDPOINT` and
`BIJECTIVE_STREAM_ENDPOINT` as for the first run, with `BIJECTIVE_SETTLES_IN` for a venue whose
rules name no settlement currency.

### The strategy engine in a container

A container is given no cgroup subtree, and the init system that delegates one on a host is not
there. The strategy engine's service therefore starts behind an entry step in the image,
`bijective-cgroup-delegate`, which does what `Delegate=yes` does and then gives every privilege
up:

1. remounts the container's own cgroup tree writable,
2. moves the container's processes into a leaf and enables the memory and pids controllers,
3. makes `/sys/fs/cgroup/bijective` and gives the user `bijective` (uid 10001) the directory and
   the three files a delegatee writes. The subtree's own limits stay root's,
4. runs the strategy engine as that user with no capability and an empty bounding set, under
   no-new-privileges.

For that step only, the service starts as root with `CHOWN`, `SETGID`, `SETPCAP`, `SETUID` and
`SYS_ADMIN`, a private cgroup namespace, and AppArmor confinement lifted (the container default
denies the remount). The composition writes all of it, and no other service holds a capability or
starts as root. Without the capability the step refuses with exit 111 and names the fix, so a
node never runs a strategy unbounded. The strategy engine is told the subtree the step made
(`--cgroup-root /sys/fs/cgroup/bijective`), not one the operator names. The host must allow
unprivileged user namespaces, as it must for a strategy engine on the host itself.

### Measured

On Docker Desktop 29.0 (Windows 11, WSL 2 backend, cgroup v2), 2026-11-29, by
`scripts/verify/container.sh`:

- The image is 265 MB, of which the Python runtime is 54 MB (211 MB without it). It holds the
  operator CLI, the programs, `python3` from the distribution with no package installer, and the
  strategy library at `/opt/bijective/lib/python`.
- With a profile drafted from the venue's published rules (`bijective-profile`), the data engine on
  the Bybit public linear stream (ETHUSDT) and again on the Hyperliquid ETH perpetual, the
  control engine in paper mode, the
  strategy engine and the operational host each reported `ready` in their containers, under a
  read-only root.
- A Python strategy ran bounded in a cgroup of its own under the handed-over subtree
  (`memory.max` 268435456), the paper control engine filled its order and told it so, and it acted
  on the fill.
- The entry step without `SYS_ADMIN` refused with the fix.
- A data engine aimed at a host that does not resolve said so in its readiness:
  `link not open, last attempt: the venue's host name did not resolve (...)`.

The CI workflow runs the same drill on every change (`container` job), on the Hyperliquid ETH
perpetual: Bybit's rules endpoint answered the hosted runners with something other than its API,
so the profile could not be drafted there. On the hosted Ubuntu runner, a Linux host with
AppArmor, every program reported `ready` in its container and the strategy ran bounded under the
handed-over subtree (2026-11-29, CI run 46220152377). The same run's first proposal was refused
because the node's mark was 5.1 s old against a 5 s bound, as a stale market must be, so the
drill's strategy asks again on a later book.

### Not yet covered

- The console binds loopback inside its container, which the host cannot reach, and it refuses
  any other address without HTTPS and client certificates
  ([Reach the console](../how_to/reach_the_console.md)). Run it on the host against the store, or
  give it the three certificate files.
- Checks are not services. Schedule them on the host.

## Operators

The control engine in live mode reads `/etc/bijective/operators.json`, the registry of who may sign
commands (see "Who is asking" in [Risk and limits](risk_and_limits.md)). Create a key with
`bijective keygen <name> <role> <directory>`, add the printed entry to the file, and keep the
private key off the node: the node holds public keys only.

## Ready is not trading

`bijective-deploy status` reports `Ready` when every core program has finished starting. The trading
state still rests at `Halted` until an authorised operator resumes it. Readiness is read from the
programs' readiness documents, never from the init system: a process that is alive and still
replaying is not ready.

## Host requirements

- Linux with systemd 250 or newer for encrypted init credentials.
- cgroup v2 with a subtree delegated to the strategy engine's unit (`Delegate=yes`, emitted by the
  generator), or the entry step of [the strategy engine in a container](#the-strategy-engine-in-a-container).
- No database or cache server is required. The event store is the durable state.
- A Windows 11 workstation qualifies through WSL 2 with systemd enabled, until a server is
  available: [Run a node on a Windows workstation](../how_to/run_a_node_on_a_windows_workstation.md).

## Venue profiles

Each venue has a profile at `/etc/bijective/profiles/<venue>.json`, which the scheduled venue check
verifies against. `crates/deployment/profiles/example.json` is a complete, valid profile for a
venue that does not exist. Four format rules a first attempt usually gets wrong:

- Wide integers travel as strings: `"price_tick": "10"`, not `10`.
- Enumerations are tagged and hyphenated: `{"rule": "increment-only"}`,
  `{"model": "published", "interval_ns": "28800000000000"}`.
- The instrument catalogue is a plain list, with the symbol as a field of each entry.
- The support entry names the same venue as the profile.

A profile carries no verification date. Whether it has been verified is recorded beside it, on the
assurance stream.

## Procedures

The [how-to guides](../how_to/index.md) cover verifying a release, installing and starting a node,
checking a node, restoring from backup, recovering an interrupted start, loading a credential and
moving a node to another host. Each guide names the drill in `scripts/` that exercises it.
