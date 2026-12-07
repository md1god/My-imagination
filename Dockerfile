# syntax=docker/dockerfile:1
# Multi-stage build: compile in a pinned Rust image, run in a pinned slim
# Debian image as a non-root user. No API keys and no local model weights are
# baked into the image; cloud credentials are injected at run time only.

FROM rust:1.88-bookworm@sha256:af306cfa71d987911a781c37b59d7d67d934f49684058f96cf72079c3626bfe0 AS builder
WORKDIR /build

# Dependency layer first (cached unless Cargo.toml/Cargo.lock change).
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
    && printf 'fn main() {}\n' > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src target/release/genesis_seed target/release/genesis_seed.d

# Application layer (skills/ is embedded with include_str! at compile time).
COPY src ./src
COPY skills ./skills
# Docker COPY preserves host/checkout mtimes, which can be OLDER than the
# dummy-build fingerprints above; without this touch Cargo would wrongly
# consider the dummy binary fresh and ship an empty main. Force recompilation
# of the real crate, then smoke-test the binary inside the build so a stale
# artifact can never slip through silently again.
RUN rm -f target/release/genesis_seed target/release/genesis_seed.d \
    && touch src/*.rs skills/*.md \
    && cargo build --release --locked \
    && strip target/release/genesis_seed \
    && mkdir -p /tmp/smoke \
    && (cd /tmp/smoke && /build/target/release/genesis_seed organism status | grep -q "الكيان")

FROM debian:12.11-slim@sha256:b1a741487078b369e78119849663d7f1a5341ef2768798f7b7406c4240f86aef
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system organism \
    && useradd --system --gid organism --home-dir /app organism

WORKDIR /app
COPY --from=builder /build/target/release/genesis_seed /usr/local/bin/genesis_seed
RUN mkdir -p /app/organism && chown -R organism:organism /app

USER organism
VOLUME ["/app/organism"]

# Batch CLI: the health check is a real invocation of the persistent-state
# loader (`organism status` reads/creates organism/state.json), not a port probe.
HEALTHCHECK --interval=30s --timeout=10s --start-period=10s --retries=3 \
    CMD ["genesis_seed", "organism", "status"]

ENV RUST_LOG=info
ENTRYPOINT ["/usr/local/bin/genesis_seed"]
