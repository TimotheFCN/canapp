FROM node:24-trixie-slim AS web
WORKDIR /src
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY apps/web/package.json apps/web/
COPY packages/api/package.json packages/api/
RUN pnpm install --frozen-lockfile
COPY tsconfig.base.json vite.config.ts ./
COPY packages/api packages/api
COPY apps/web apps/web
RUN pnpm --filter @canapp/web build

FROM rust:1-trixie AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY tools/fake-provider tools/fake-provider
COPY server server
RUN cargo build --release --locked -p canapp

FROM debian:trixie-slim
LABEL org.opencontainers.image.source=https://github.com/TimotheFCN/canapp \
  org.opencontainers.image.description="Your live TV, films and series in one place" \
  org.opencontainers.image.licenses=AGPL-3.0-only
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates ffmpeg \
  && rm -rf /var/lib/apt/lists/* \
  && install -d -o 1000 -g 1000 /data
COPY --from=server /src/target/release/canapp /usr/local/bin/canapp
COPY --from=web /src/apps/web/dist /usr/share/canapp/web
COPY LICENSE /usr/share/canapp/LICENSE
ENV CANAPP_DB=/data/canapp.db CANAPP_PAGES=/usr/share/canapp/web
# By default every thread keeps memory of its own, and an import leaves much of it unused.
ENV MALLOC_ARENA_MAX=2
USER 1000:1000
VOLUME /data
EXPOSE 8100
ENTRYPOINT ["canapp"]
CMD ["serve", "--listen", "0.0.0.0:8100"]
