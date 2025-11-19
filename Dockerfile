# Multi-stage build for optimal image size
FROM rust:1.75-slim as builder

# Install dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy manifests
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

# Build for release
RUN cargo build --release --bin muro

# Runtime stage
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN useradd -m -u 1000 muro && \
    mkdir -p /etc/muro /var/log/muro && \
    chown -R muro:muro /etc/muro /var/log/muro

WORKDIR /app

# Copy binary from builder
COPY --from=builder /app/target/release/muro /usr/local/bin/muro

# Copy default config
COPY config/config.toml /etc/muro/config.toml

# Copy dashboard
COPY dashboard /app/dashboard

# Set ownership
RUN chown -R muro:muro /app

USER muro

# Expose ports
EXPOSE 8080 9090

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -f http://localhost:9090/metrics || exit 1

ENTRYPOINT ["/usr/local/bin/muro"]
CMD ["--config", "/etc/muro/config.toml"]
