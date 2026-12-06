# syntax=docker/dockerfile:1.7
FROM node:24-bookworm-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY tsconfig.json vite.config.ts ./
COPY resources ./resources
COPY public ./public
RUN npm run build

FROM rust:1.100-bookworm AS build
WORKDIR /app
ENV CARGO_BUILD_BUILD_DIR=/app/target CARGO_INCREMENTAL=0
COPY Cargo.toml Cargo.lock build.rs rustfmt.toml ./
COPY .cargo ./.cargo
COPY src ./src
COPY database ./database
COPY resources/views ./resources/views
COPY resources/fonts ./resources/fonts
COPY resources/js/i18n ./resources/js/i18n
COPY tests ./tests
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked && cp target/release/athenemy /usr/local/bin/athenemy

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl tini \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /srv/athenemy athenemy
WORKDIR /srv/athenemy
COPY --from=build /usr/local/bin/athenemy /usr/local/bin/athenemy
COPY resources/views ./resources/views
COPY public ./public
COPY database/fixtures ./database/fixtures
COPY --from=assets /app/public/build ./public/build
RUN mkdir -p storage/app/public storage/app/private storage/app/scorm storage/logs \
    && touch .env && chown -R athenemy:athenemy /srv/athenemy
USER athenemy
ENV APP_ENV=production APP_DEBUG=false SERVER_HOST=0.0.0.0 SERVER_PORT=8000 LOG_CHANNEL=stderr
EXPOSE 8000
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD curl -fsS http://127.0.0.1:8000/up || exit 1
ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["athenemy"]
