# syntax=docker/dockerfile:1
FROM rust:1.100.1-slim-trixie@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578 AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    curl ca-certificates && \
    rm -rf /var/lib/apt/lists/*

# Instala cargo-leptos 0.3.11 (aarch64-unknown-linux-gnu) com SHA-256 verificado
ENV CARGO_LEPTOS_VERSION=0.3.11
ENV CARGO_LEPTOS_SHA256=8aa36d841d69fb62fa00a3e0d8670a52dc16a9a94c2c6f96c545d889c49f18aa
RUN curl -fsSL "https://github.com/leptos-rs/cargo-leptos/releases/download/v${CARGO_LEPTOS_VERSION}/cargo-leptos-aarch64-unknown-linux-gnu.tar.gz" -o /tmp/cargo-leptos.tar.gz && \
    echo "${CARGO_LEPTOS_SHA256}  /tmp/cargo-leptos.tar.gz" | sha256sum -c - && \
    tar -xzf /tmp/cargo-leptos.tar.gz -C /usr/local/bin --strip-components=1 cargo-leptos-aarch64-unknown-linux-gnu/cargo-leptos && \
    rm /tmp/cargo-leptos.tar.gz

RUN rustup target add wasm32-unknown-unknown

COPY . .
RUN cargo leptos build --release --cargo-locked

FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0 AS runtime
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates && \
    rm -rf /var/lib/apt/lists/* && \
    useradd -u 1000 -m appuser
USER 1000:1000
COPY --from=builder /app/target/release/server-pulse /app/server-pulse
COPY --from=builder /app/target/site /app/site
ENV LEPTOS_OUTPUT_NAME=server-pulse LEPTOS_SITE_ROOT=site LEPTOS_SITE_PKG_DIR=pkg LEPTOS_SITE_ADDR=0.0.0.0:8080 LEPTOS_ENV=PROD
EXPOSE 8080
CMD ["./server-pulse"]