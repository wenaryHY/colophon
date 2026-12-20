FROM node:22-bookworm-slim AS frontend
WORKDIR /app/src/admin/ui
COPY src/admin/ui/package*.json ./
RUN npm ci
COPY src/admin/ui/ .
RUN npm run build

# Compile against the same libc as the runtime on both supported architectures.
FROM rust:1.95-slim-bookworm AS backend
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libsqlite3-dev && \
    rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY .sqlx ./.sqlx
COPY crates ./crates
COPY src-tauri ./src-tauri
COPY migrations ./migrations
COPY themes/default ./themes/default
COPY config/default.toml ./config/
COPY static ./static
COPY --from=frontend /app/src/admin/dist ./src/admin/dist
ENV SQLX_OFFLINE=true
RUN cargo build --locked --release -j 2 -p colophon-server --bin colophon

FROM debian:bookworm-slim AS runtime
ARG TARGETARCH
RUN groupadd -r colophon && useradd -r -g colophon -d /app -s /usr/sbin/nologin colophon
RUN set -eu; \
    case "$TARGETARCH" in \
      amd64) arch=x86_64; digest=f9139fb9796a4c6e61bd160e1309450e954686584d91350dec849a4b6c638e54 ;; \
      arm64) arch=arm64; digest=7f023f620183aee439202430758a3e8b6b31d7302fd2ba6ff486bb4c3a4a32d5 ;; \
      *) echo "Unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    apt-get update; \
    apt-get install -y --no-install-recommends ca-certificates libsqlite3-0 curl gettext-base; \
    curl -fsSL --retry 3 "https://github.com/benbjohnson/litestream/releases/download/v0.5.11/litestream-0.5.11-linux-${arch}.deb" -o /tmp/litestream.deb; \
    echo "$digest  /tmp/litestream.deb" | sha256sum -c -; \
    apt-get install -y /tmp/litestream.deb; \
    rm -f /tmp/litestream.deb; rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY config/litestream.yml /app/config/
COPY --chmod=755 docker/entrypoint.sh /app/entrypoint.sh
RUN mkdir -p uploads backups data static themes plugins && \
    chown colophon:colophon uploads backups data static themes plugins

ENV RUST_LOG=info \
    COLOPHON__RUNTIME__MODE=production \
    COLOPHON__SERVER__HOST=0.0.0.0 \
    COLOPHON__SERVER__PORT=2000 \
    COLOPHON__DATABASE__URL=sqlite:///app/data/colophon.db?mode=rwc \
    COLOPHON__STORAGE__UPLOAD_DIR=/app/uploads \
    LITESTREAM_ENABLED=1

EXPOSE 2000
HEALTHCHECK --interval=30s --timeout=3s CMD curl -f http://127.0.0.1:2000/api/v1/health | grep -q '"db":"ok"'
VOLUME ["/app/uploads", "/app/backups", "/app/data"]
USER colophon
ENTRYPOINT ["/app/entrypoint.sh"]
COPY --from=backend /app/target/release/colophon /app/colophon
