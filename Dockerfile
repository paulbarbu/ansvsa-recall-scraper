# Multi-stage Dockerfile for building and running the recall-scraper Rust app
# Build stage
FROM rust:1-bookworm AS builder
WORKDIR /usr/src/recall-scraper

COPY Cargo.toml Cargo.lock ./
COPY src ./src
# Bundled intermediate certificate for ansvsa.ro (compiled into the binary)
COPY certs ./certs

RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /usr/src/recall-scraper/target/release/recall-scraper /usr/local/bin/recall-scraper

# The SQLite DB lives in /data; mount a host directory there so it survives between runs.
# Run with `--user $(id -u):$(id -g)` so the DB file is owned by the host user.
RUN mkdir /data && chmod 777 /data
VOLUME /data
WORKDIR /data
ENV RECALL_DB=/data/items.db

CMD ["recall-scraper"]
