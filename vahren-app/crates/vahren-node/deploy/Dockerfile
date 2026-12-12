# Minimal reproducible multi-stage Dockerfile for Vahren Home Sanctuary Box (vahren-node)
FROM rust:1.88-slim-bookworm AS builder
WORKDIR /src
COPY vahren-core ./vahren-core
COPY vahren-app ./vahren-app
WORKDIR /src/vahren-app
RUN cargo build --release -p vahren-node

FROM debian:bookworm-slim
RUN useradd --system --create-home --home-dir /var/lib/vahren-node vahren
COPY --from=builder /src/vahren-app/target/release/vahren-node /usr/local/bin/vahren-node
USER vahren
VOLUME ["/var/lib/vahren-node"]
ENV VAHREN_NODE_BIND=0.0.0.0:18770
ENV VAHREN_NODE_DATA_DIR=/var/lib/vahren-node
EXPOSE 18770
ENTRYPOINT ["/usr/local/bin/vahren-node"]
