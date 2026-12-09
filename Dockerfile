# syntax=docker/dockerfile:1
FROM rust:1.100.1-slim-trixie AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    clang lld pkg-config libssl-dev curl ca-certificates && \
    rm -rf /var/lib/apt/lists/*

# Instala cargo-leptos 0.3.11 (aarch64-unknown-linux-gnu) com SHA-256 verificado
ENV CARGO_LEPTOS_VERSION=0.3.11
ENV CARGO_LEPTOS_SHA256=8aa36d841d69fb62fa00a3e0d8670a52dc16a9a94c2c6f96c545d889c49f18aa
RUN curl -fsSL "https://github.com/leptos-rs/cargo-leptos/releases/download/v${CARGO_LEPTOS_VERSION}/cargo-leptos-aarch64-unknown-linux-gnu.tar.gz" -o /tmp/cargo-leptos.tar.gz && \
    echo "${CARGO_LEPTOS_SHA256}  /tmp/cargo-leptos.tar.gz" | sha256sum -c - && \
    tar -xzf /tmp/cargo-leptos.tar.gz -C /usr/local/bin cargo-leptos && \
    rm /tmp/cargo-leptos.tar.gz

COPY . .
RUN cargo leptos build --release --locked

FROM debian:trixie-slim AS runtime
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates && \
    rm -rf /var/lib/apt/lists/* && \
    useradd -u 1000 -m appuser
USER 1000:1000
COPY --from=builder /app/target/release/server /app/server
COPY --from=builder /app/target/site /app/site
ENV RUST_LOG=error
EXPOSE 8080
CMD ["./server"]