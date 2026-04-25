# Multi-stage build: compile once, ship a tiny runtime image.
#
# Stage 1: cargo-chef-style layer caching — build deps first so downstream code changes
# don't bust the expensive dep compile. We do this in plain cargo (not cargo-chef) to
# avoid adding another dep.

FROM rust:1.82-slim-bookworm AS builder

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Prime the dep cache by building an empty crate with the same Cargo.toml.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src src/bin \
    && echo 'fn main(){}' > src/main.rs \
    && echo 'fn main(){}' > src/bin/mcp_server.rs \
    && cargo build --release \
    && rm -rf src

# Real source + migrations.
COPY src ./src
COPY migrations ./migrations

# `touch` so cargo picks up the new entrypoint mtime.
RUN touch src/main.rs src/bin/mcp_server.rs \
    && cargo build --release --bin signalhouse-backend --bin signalhouse-mcp

# ── Runtime image ─────────────────────────────────────────────────────────────────
# Debian slim with only the runtime libs we need. If you want smaller, switch to
# distroless — but the `migrations` glob at runtime needs /bin/sh-free handling, so
# we stick with debian-slim here.
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Non-root user: every production container should drop privileges.
RUN useradd --system --uid 10001 --home /app --shell /usr/sbin/nologin signalhouse
WORKDIR /app
USER signalhouse

COPY --from=builder /app/target/release/signalhouse-backend /usr/local/bin/signalhouse-backend
COPY --from=builder /app/target/release/signalhouse-mcp /usr/local/bin/signalhouse-mcp
COPY --from=builder /app/migrations /app/migrations

ENV BIND_HOST=0.0.0.0 \
    PORT=3001 \
    RUST_LOG=info

EXPOSE 3001

# Health check — if the binary can reach its own /api/health, we're serving traffic.
HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD /bin/sh -c 'exec 3<>/dev/tcp/127.0.0.1/${PORT:-3001} && printf "GET /api/health HTTP/1.0\r\n\r\n" >&3 && head -n1 <&3 | grep -q 200' \
    || exit 1

ENTRYPOINT ["/usr/local/bin/signalhouse-backend"]
