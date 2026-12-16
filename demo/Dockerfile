# Ledger on Shale: engine + API + web page in one container.
# Build from the repo root:  docker build -f demo/Dockerfile -t shale-demo .

# ---- build the shale engine (same cached recipe as the root Dockerfile)
FROM lukemathwalker/cargo-chef:latest-rust-1-bookworm AS chef
WORKDIR /app

FROM chef AS planner
COPY Cargo.toml ./
COPY crates ./crates
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
RUN apt-get update && apt-get install -y cmake pkg-config && rm -rf /var/lib/apt/lists/*
COPY --from=planner /app/recipe.json recipe.json
ENV CARGO_BUILD_JOBS=2
RUN cargo chef cook --release --bin shale --recipe-path recipe.json
COPY Cargo.toml ./
COPY crates ./crates
RUN cargo build --release --bin shale

# ---- runtime: Python API + the engine binary + the spreadsheets
FROM python:3.12-slim-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/shale /usr/local/bin/shale

WORKDIR /app
COPY demo/requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt
COPY demo/api ./api
COPY demo/queries ./queries
COPY demo/web ./web
COPY demo/data ./data
COPY demo/docker-start.sh ./docker-start.sh
RUN chmod +x docker-start.sh && useradd -r -u 10001 shale && chown -R shale /app
USER shale

ENV PUBLIC_DEMO=1 \
    SHALE_ENGINE_URL=http://127.0.0.1:8080 \
    PORT=8000
EXPOSE 8000
CMD ["./docker-start.sh"]
