FROM node:26-bookworm-slim AS web
WORKDIR /build/web
RUN npm install -g pnpm@11.25.0
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY web/ ./
COPY docs/ ../docs/
RUN pnpm run build

FROM rust:1-bookworm AS rust
WORKDIR /build
COPY Cargo.lock Cargo.toml ./
COPY src/ src/
COPY web/src/hbeu.json web/src/hbeu.json
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends socat curl \
    && rm -rf /var/lib/apt/lists/* && mkdir -p /app/.data && chown 10001:10001 /app/.data
WORKDIR /app
COPY --from=rust /build/target/release/qidi bin/qidi
COPY --from=web /build/web/dist web/dist
COPY LICENSE NOTICE.md scripts/container.sh ./
USER 10001:10001
STOPSIGNAL SIGINT
ENTRYPOINT ["sh", "./container.sh"]
