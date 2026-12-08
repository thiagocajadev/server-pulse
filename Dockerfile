FROM rust:1.100.1-slim AS build
WORKDIR /app
COPY . .
RUN cargo build --release --locked --features ssr

FROM debian:trixie-slim
COPY --from=build /app/target/release/server-pulse /usr/local/bin/server-pulse
USER 10001
CMD ["server-pulse"]
