FROM lukemathwalker/cargo-chef:latest-rust-1-bookworm AS chef
WORKDIR /app

FROM chef AS planner
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
RUN apt-get update && apt-get install -y cmake pkg-config && rm -rf /var/lib/apt/lists/*
COPY --from=planner /app/recipe.json recipe.json
ENV CARGO_BUILD_JOBS=2
RUN cargo chef cook --release --bin shale --recipe-path recipe.json
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release --bin shale

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates tesseract-ocr && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/shale /usr/local/bin/shale
COPY docker-entrypoint.sh /usr/local/bin/docker-entrypoint.sh
RUN chmod +x /usr/local/bin/docker-entrypoint.sh

VOLUME ["/data"]
EXPOSE 8787
ENV PORT=8787
ENV SHALE_CACHE_DIR=/data
ENV SHALE_ENGINE_URL=http://127.0.0.1:8080
ENTRYPOINT ["/usr/local/bin/docker-entrypoint.sh"]
