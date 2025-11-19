# Configuration Guide

Comprehensive guide to configuring MURO for your environment.

## Configuration File

MURO uses TOML format for configuration. Default location: `/etc/muro/config.toml`

## Server Configuration

```toml
[server]
listen = "0.0.0.0:8080"        # Listen address and port
tls_enabled = false             # Enable TLS/SSL
tls_cert = "/path/to/cert.crt" # TLS certificate path
tls_key = "/path/to/key.key"   # TLS private key path
worker_threads = 0              # 0 = auto (number of CPU cores)
max_connections = 100000        # Maximum concurrent connections
connection_timeout = 30         # Connection timeout in seconds
keepalive_timeout = 60          # Keep-alive timeout in seconds
```

### Performance Tuning

**For high-traffic sites (100k+ req/s):**
```toml
worker_threads = 0              # Use all CPU cores
max_connections = 500000
keepalive_timeout = 120         # Longer keep-alive
```

**For memory-constrained systems:**
```toml
worker_threads = 2
max_connections = 10000
keepalive_timeout = 30
```

## Backend Configuration

Configure one or more backend servers:

```toml
[[backends]]
name = "backend-1"
address = "192.168.1.100"
port = 8081
weight = 1                      # Load balancing weight
max_connections = 1000          # Per-backend connection limit
health_check_interval = 10      # Seconds between health checks
health_check_path = "/health"   # Health check endpoint
health_check_timeout = 5        # Health check timeout

[[backends]]
name = "backend-2"
address = "192.168.1.101"
port = 8081
weight = 2                      # 2x traffic vs backend-1
max_connections = 2000
health_check_interval = 10
health_check_path = "/health"
health_check_timeout = 5
```

### Load Balancing Strategies

MURO supports multiple algorithms (configured in code):

1. **Round-Robin** (default): Distributes requests evenly
2. **Least Connections**: Routes to backend with fewest active connections
3. **IP Hash**: Consistent routing based on client IP

## Security Configuration

```toml
[security]
waf_enabled = true                          # Enable Web Application Firewall
rate_limiting_enabled = true                # Enable rate limiting
ml_enabled = true                           # Enable ML classification

redis_url = "redis://127.0.0.1:6379"       # Redis for rate limiting

# Rate Limiting
rate_limit_requests_per_minute = 60        # Requests allowed per minute per IP
rate_limit_burst = 10                      # Burst allowance
block_duration_seconds = 300               # How long to block violators

# ML Classifier
threat_score_threshold = 70                # Block if score >= threshold (0-100)

# Challenge System (future)
challenge_enabled = false                  # Enable captcha/JS challenges

# IP Lists
whitelist_ips = [
    "10.0.0.1",                           # Single IP
    "192.168.1.0/24",                     # CIDR range
]

blacklist_ips = [
    "1.2.3.4",
]
```

### WAF Configuration

WAF rules are compiled into the binary. To customize:

1. Edit `crates/muro-waf/src/lib.rs`
2. Add custom rules:

```rust
waf.add_rule(WafRule {
    id: "custom-001".to_string(),
    name: "Block suspicious user agents".to_string(),
    pattern: r"(?i)(scan|hack|exploit)".to_string(),
    compiled: None,
    severity: Severity::High,
    category: RuleCategory::Custom,
    enabled: true,
});
```

3. Rebuild: `cargo build --release`

### Rate Limiting Strategies

**Strict (API Protection):**
```toml
rate_limit_requests_per_minute = 30
rate_limit_burst = 5
block_duration_seconds = 600
```

**Moderate (Web Application):**
```toml
rate_limit_requests_per_minute = 100
rate_limit_burst = 20
block_duration_seconds = 300
```

**Lenient (Public Content):**
```toml
rate_limit_requests_per_minute = 300
rate_limit_burst = 50
block_duration_seconds = 60
```

### Threat Score Configuration

Threat scores combine signals from WAF, ML, and behavior analysis:

- **0-29**: Low risk - Allow
- **30-69**: Medium risk - Monitor
- **70-100**: High risk - Block

```toml
threat_score_threshold = 70  # Recommended default
threat_score_threshold = 50  # More aggressive
threat_score_threshold = 85  # More permissive
```

## Cache Configuration

```toml
[cache]
enabled = true                  # Enable HTTP caching
max_size_mb = 1024             # Maximum cache size (1GB)
default_ttl_seconds = 300      # Default cache TTL (5 min)
compression_enabled = true     # Compress cached content
compression_min_size = 1024    # Min size for compression (bytes)
```

### Cache Strategies

**High-traffic static site:**
```toml
enabled = true
max_size_mb = 4096            # 4GB cache
default_ttl_seconds = 3600    # 1 hour
compression_enabled = true
```

**Dynamic API:**
```toml
enabled = false               # Disable caching
```

**Mixed content:**
```toml
enabled = true
max_size_mb = 2048
default_ttl_seconds = 60      # Short TTL
compression_enabled = true
```

## Logging Configuration

```toml
[logging]
level = "info"                 # trace, debug, info, warn, error
format = "Json"                # Json or Pretty
output = "stdout"              # stdout, stderr, or file path
```

### Log Levels

- **trace**: Very verbose, includes all debug info
- **debug**: Detailed logging for troubleshooting
- **info**: Normal operational logging (recommended)
- **warn**: Warning messages only
- **error**: Error messages only

### Structured Logging

With `format = "Json"`, logs are machine-readable:

```json
{
  "timestamp": "2024-01-15T10:30:45Z",
  "level": "INFO",
  "message": "Request blocked by WAF",
  "client_ip": "192.168.1.100",
  "path": "/api/users",
  "rule_id": "sqli-001"
}
```

## Metrics Configuration

```toml
[metrics]
enabled = true                 # Enable Prometheus metrics
listen = "0.0.0.0:9090"       # Metrics endpoint address
```

Access metrics at: `http://your-server:9090/metrics`

## Environment Variables

Override config values with environment variables:

```bash
# Server
export MURO_LISTEN="0.0.0.0:8080"
export MURO_WORKER_THREADS=8

# Security
export MURO_REDIS_URL="redis://redis-server:6379"
export MURO_WAF_ENABLED=true
export MURO_RATE_LIMIT_RPM=100

# Logging
export RUST_LOG=debug
export RUST_BACKTRACE=1
```

## Configuration Examples

### Example 1: Small Business Website

```toml
[server]
listen = "0.0.0.0:80"
worker_threads = 2
max_connections = 10000

[[backends]]
name = "web-server"
address = "localhost"
port = 8080
weight = 1

[security]
waf_enabled = true
rate_limiting_enabled = true
ml_enabled = false
rate_limit_requests_per_minute = 100

[cache]
enabled = true
max_size_mb = 512
default_ttl_seconds = 300
```

### Example 2: High-Traffic API

```toml
[server]
listen = "0.0.0.0:443"
tls_enabled = true
tls_cert = "/etc/muro/api.crt"
tls_key = "/etc/muro/api.key"
worker_threads = 0
max_connections = 100000

[[backends]]
name = "api-1"
address = "10.0.1.10"
port = 8080
weight = 1

[[backends]]
name = "api-2"
address = "10.0.1.11"
port = 8080
weight = 1

[security]
waf_enabled = true
rate_limiting_enabled = true
ml_enabled = true
rate_limit_requests_per_minute = 1000
threat_score_threshold = 80

[cache]
enabled = false
```

### Example 3: E-commerce Platform

```toml
[server]
listen = "0.0.0.0:443"
tls_enabled = true
worker_threads = 0
max_connections = 50000

[[backends]]
name = "web-1"
address = "10.0.2.10"
port = 3000
weight = 1

[[backends]]
name = "web-2"
address = "10.0.2.11"
port = 3000
weight = 1

[security]
waf_enabled = true
rate_limiting_enabled = true
ml_enabled = true
rate_limit_requests_per_minute = 200
threat_score_threshold = 70

whitelist_ips = [
    "10.0.3.0/24",  # Office network
]

[cache]
enabled = true
max_size_mb = 2048
default_ttl_seconds = 120
compression_enabled = true
```

## Hot Reload

MURO supports configuration hot-reload (planned feature):

```bash
# Send SIGHUP to reload config
sudo kill -HUP $(pidof muro)

# Or via systemd
sudo systemctl reload muro
```

## Configuration Validation

Validate config before starting:

```bash
muro --config /etc/muro/config.toml --validate
```

## Best Practices

1. **Always use TLS in production**
2. **Set appropriate rate limits** based on your traffic patterns
3. **Whitelist your monitoring/admin IPs**
4. **Enable all protection layers** unless you have specific reasons not to
5. **Monitor metrics regularly** to tune thresholds
6. **Use structured JSON logging** for easier analysis
7. **Configure health checks** on all backends
8. **Set reasonable cache sizes** based on available RAM
9. **Test configuration changes** in staging first
10. **Keep backups** of working configurations

## Next Steps

- [Security Best Practices](SECURITY.md)
- [Performance Tuning](PERFORMANCE.md)
- [Troubleshooting](TROUBLESHOOTING.md)
