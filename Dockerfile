# syntax=docker/dockerfile:1
# forkable suite gateway — a thin Rust front door. Multi-stage build of the binary,
# then a slim runtime carrying the binary + the vendored @0/ui shell assets.

# --- Stage 1: build --------------------------------------------------------------
FROM rust:1-bookworm AS build
WORKDIR /src
RUN apt-get update \
 && apt-get install -y --no-install-recommends build-essential pkg-config \
 && rm -rf /var/lib/apt/lists/*
COPY . .
RUN cargo build --release -p gateway-server

# --- Stage 2: runtime ------------------------------------------------------------
FROM debian:bookworm-slim
# ca-certificates: reqwest (rustls) needs the trust store to reach id0 over HTTPS.
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 gateway
COPY --from=build /src/target/release/gateway-server /usr/local/bin/gateway-server
COPY assets /app/assets
USER gateway
EXPOSE 8099
# ID0_URL and GATEWAY_APPS have no defaults — provide them at runtime.
ENV BIND_ADDR=0.0.0.0:8099 \
    ASSETS_DIR=/app/assets
ENTRYPOINT ["gateway-server"]
