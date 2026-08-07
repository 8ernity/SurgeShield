# Stage 1: Build release binary inside Rust environment
FROM rust:1-slim AS builder

WORKDIR /usr/src/surgeshield

# Install build dependencies
RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

# Copy repository source code
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY examples ./examples
COPY scripts ./scripts

# Build release binary for the Axum server
RUN cargo build --release --example axum_server

# Stage 2: Lightweight runtime container
FROM debian:bookworm-slim

WORKDIR /app

# Install ca-certificates for TLS and curl for health checks
RUN apt-get update && apt-get install -y ca-certificates curl && rm -rf /var/lib/apt/lists/*

# Copy compiled release binary from builder stage
COPY --from=builder /usr/src/surgeshield/target/release/examples/axum_server /app/surgeshield

# Copy default configuration file
COPY surgeshield.toml /app/surgeshield.toml

EXPOSE 3000

ENV RUST_LOG=info

CMD ["/app/surgeshield"]
