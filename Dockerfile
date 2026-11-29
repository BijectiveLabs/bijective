# syntax=docker/dockerfile:1
# One image holds every program of the deployment manifest at the path the manifest names.
# The composition (`bijective-deploy compose`) chooses which program a container runs.

FROM rust:1.97.1-slim-bookworm AS build
WORKDIR /src
COPY . .
# The caches keep a rebuild from compiling every dependency again. Nothing in them reaches the
# image: only the copied binaries leave this stage.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked --workspace --bins \
 && mkdir -p /out \
 && find target/release -maxdepth 1 -type f -perm -u+x \( -name bijective -o -name 'bijective-*' \) \
    -exec cp {} /out/ \;

FROM debian:bookworm-slim
# The venue sockets verify TLS against the system's trust roots, and the slim base ships none:
# without this package no venue connection can be made from the image. Python runs client
# strategies, from the distribution and with no package installer: a strategy imports the standard
# library and `bijective_strategy` only.
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates python3 \
 && rm -rf /var/lib/apt/lists/*
# Fixed numeric identity so a volume's ownership means the same on every host.
RUN groupadd --system --gid 10001 bijective \
 && useradd --system --uid 10001 --gid 10001 --home-dir /nonexistent --shell /usr/sbin/nologin bijective \
 && mkdir -p /opt/bijective/bin /opt/bijective/lib/python /var/lib/bijective/store /run/bijective \
 && chown -R bijective /var/lib/bijective /run/bijective
COPY --from=build /out/ /opt/bijective/bin/
COPY python/bijective-strategy/src/bijective_strategy /opt/bijective/lib/python/bijective_strategy
# Executable whatever mode the checkout gave it: a Windows checkout keeps none.
COPY --chmod=0755 crates/deployment/container/bijective-cgroup-delegate /opt/bijective/bin/
USER bijective
