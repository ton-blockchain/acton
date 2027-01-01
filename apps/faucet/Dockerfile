# syntax=docker/dockerfile:1

FROM oven/bun:1.4.4-slim AS frontend-builder

WORKDIR /workspace

COPY package.json bun.lock ./
COPY packages ./packages
RUN bun install --frozen-lockfile --filter @acton/faucet-ui \
    && bun --filter @acton/faucet-ui build

FROM rust:1.100.0-slim-bookworm AS rust-builder

WORKDIR /build/apps/faucet
ARG VCS_REF=unknown

RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential pkg-config ca-certificates git libssl-dev \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml /build/Cargo.toml
COPY src/lib.rs /build/src/lib.rs
COPY crates/toncenter /build/crates/toncenter
COPY libs/rston /build/libs/rston
COPY apps/faucet/Cargo.toml apps/faucet/Cargo.lock apps/faucet/rust-toolchain.toml apps/faucet/build.rs ./
COPY apps/faucet/crates ./crates
COPY apps/faucet/src ./src
COPY apps/faucet/faucet-cli ./faucet-cli
COPY --from=frontend-builder /workspace/packages/faucet-ui/dist /build/packages/faucet-ui/dist

RUN FAUCET_GIT_HASH="${VCS_REF}" cargo build --release --locked --bins

FROM debian:bookworm-slim AS runtime
ARG BUILD_VERSION=dev
ARG SOURCE_URL=https://github.com/ton-blockchain/acton
ARG VCS_REF=unknown

LABEL org.opencontainers.image.title="faucet" \
      org.opencontainers.image.description="TON testnet faucet backend" \
      org.opencontainers.image.source="${SOURCE_URL}" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0" \
      org.opencontainers.image.version="${BUILD_VERSION}" \
      org.opencontainers.image.revision="${VCS_REF}"

RUN groupadd --gid 10001 faucet \
    && useradd --uid 10001 --gid faucet --create-home --home-dir /var/lib/faucet --shell /usr/sbin/nologin --no-log-init faucet

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 libsqlite3-0 sqlite3 tini wget \
    && rm -rf /var/lib/apt/lists/*

RUN mkdir -p /data/faucet /data/antifraud && chown -R faucet:faucet /data

WORKDIR /var/lib/faucet

COPY --from=rust-builder /build/apps/faucet/target/release/faucet /usr/local/bin/faucet
COPY --from=rust-builder /build/apps/faucet/target/release/faucet-cli /usr/local/bin/faucet-cli

USER faucet

ENV DATABASE_URL=sqlite:///data/faucet/db.sqlite \
    HOST=0.0.0.0 \
    PORT=3000 \
    LOG_LEVEL=info \
    LOG_FORMAT=json

EXPOSE 3000

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD wget --quiet --output-document=- http://127.0.0.1:3000/healthz || exit 1

ENTRYPOINT ["tini", "--"]
CMD ["faucet"]
