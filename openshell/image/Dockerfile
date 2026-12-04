# syntax=docker/dockerfile:1.27@sha256:4edf897a3ffa55b89f906fc8cc78afdb3f1834cc9c7083565e611a8a7d5fe99e
# The factory environment: the template's Rust toolchain, which builds the server, and
# Node.js with n8n from the VeoveoAI fork, which the server runs as its child. Both are
# Debian trixie (glibc), as the installation's Lore CLI that every start runs is.
#
# n8n 3.4.4 from VeoveoAI/n8n, commit 4132d3daa20fd7a5abf73d33058b793f56e8b45b.
# The fork's VEOVEO_FORK.md records the integration contracts. Its native Debian
# image uses Node 26.13.1. Only the factory's BuildKit reaches this registry.
FROM registry.veoveo-system.svc.cluster.local:5000/veoveo/n8n@sha256:c5240d238f26c65de0b0dae668ac1c5e7db93863457d7529f8d780f0a212138d AS n8n

FROM rust:1.100.0-trixie@sha256:223cc32ddca8f3ee90c436dbc94b6b5f052ea7f9653c5201e9612f08ad7d21b8
USER root
# librdkafka1 is the one runtime library of n8n's native modules that the Rust image lacks.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates clang cmake git pkg-config tzdata librdkafka1 \
    && rm -rf /var/lib/apt/lists/* /var/log/apt /var/log/dpkg.log \
    && rustup component add clippy rustfmt
# Copy the regular DHI executable into the program path the policy names. Both
# images are Debian trixie, so native modules use the same glibc and libstdc++.
COPY --from=n8n /usr/bin/node /usr/local/bin/node
COPY --from=n8n /usr/local/lib/node_modules/n8n /usr/local/lib/node_modules/n8n
RUN test "$(node -p 'process.execPath')" = /usr/local/bin/node \
    && ln -s /usr/local/lib/node_modules/n8n/bin/n8n /usr/local/bin/n8n \
    && node --version && n8n --version
ENV NODE_ENV=production NODE_PATH=/usr/local/lib/node_modules
# The persistent disk keeps fetched crates across restarts; cargo fetches pinned git
# dependencies with git, which the policy admits.
ENV CARGO_HOME=/sandbox/.cargo CARGO_NET_GIT_FETCH_WITH_CLI=true
# OpenShell runs the workload as uid 10001.
RUN groupadd --gid 10001 sandbox \
    && useradd --create-home --uid 10001 --gid 10001 --shell /bin/bash sandbox \
    && chown -R sandbox:sandbox /usr/local/rustup /usr/local/cargo \
    && mkdir -p /sandbox && chown sandbox:sandbox /sandbox
USER sandbox
WORKDIR /sandbox
