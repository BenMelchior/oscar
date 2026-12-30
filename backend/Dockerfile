# Build
# Same version as rust-toolchain.toml and the CI backend job.
FROM rust:1.99-bookworm AS builder
WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY templates ./templates

RUN cargo build --release

# Run
FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --system --create-home --home-dir /app --shell /usr/sbin/nologin appuser

WORKDIR /app

COPY --from=builder /build/target/release/oscar-backend /app/oscar-backend
COPY --from=builder /build/templates /app/templates

# Roster export dirs (IMAP writes pending; processor uses archive/failures)
RUN mkdir -p /data/roster/pending /data/roster/archive /data/roster/failures \
    && chown -R appuser:appuser /app /data/roster

USER appuser

ENV ROSTER_EXPORT_TMP_PATH=/data/roster

EXPOSE 8080

CMD ["/app/oscar-backend"]
