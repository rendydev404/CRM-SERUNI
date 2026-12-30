# syntax=docker/dockerfile:1
FROM node:24-trixie-slim AS web
WORKDIR /web
RUN npm install -g pnpm@11.22.0
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml web/.npmrc ./
RUN pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm build

FROM rust:1.100-slim-trixie AS build
WORKDIR /src
COPY .cargo .cargo
COPY Cargo.toml Cargo.lock ./
# Pustaka dibangun di lapisan sendiri, jadi perubahan kode tidak membangunnya ulang.
RUN mkdir src && echo 'fn main() {}' > src/main.rs && touch src/lib.rs && cargo build --release --locked && rm -rf src
COPY migrations migrations
COPY src src
COPY --from=web /web/dist web/dist
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* && useradd --system --uid 10001 crm
COPY --from=build /src/target/release/crm /usr/local/bin/crm
USER crm
ENV BIND=0.0.0.0:8791
EXPOSE 8791
HEALTHCHECK --interval=15s --timeout=5s --start-period=20s CMD curl -fsS http://127.0.0.1:8791/healthz || exit 1
CMD ["crm"]
