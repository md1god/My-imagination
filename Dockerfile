# Multi-stage build: compile in Rust image, run in a small Debian image.
FROM rust:1-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY skills ./skills
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /build/target/release/genesis_seed /usr/local/bin/genesis_seed
ENV RUST_LOG=info
ENTRYPOINT ["/usr/local/bin/genesis_seed"]
