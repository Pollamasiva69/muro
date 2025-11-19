# 🚀 MURO Quick Start Guide

Get MURO up and running in 5 minutes!

## Prerequisites

- Docker and Docker Compose installed
- 4GB RAM minimum
- Linux, macOS, or Windows with WSL2

## Step 1: Clone & Start

```bash
# Clone repository
git clone https://github.com/yourusername/muro.git
cd muro

# Start all services
docker-compose up -d

# Wait for services to start (~30 seconds)
docker-compose logs -f muro
```

## Step 2: Verify Installation

```bash
# Check if MURO is running
curl http://localhost:8080

# Check metrics
curl http://localhost:9090/metrics

# View dashboard
open http://localhost:8080/dashboard
```

You should see the backend server response and the MURO dashboard.

## Step 3: Test Protection

### Test Rate Limiting

```bash
# Send 100 requests quickly
for i in {1..100}; do
    curl -s http://localhost:8080 &
done
wait

# Some requests should be rate-limited (HTTP 429)
```

### Test WAF Protection

```bash
# SQL Injection attempt (should be blocked)
curl "http://localhost:8080?id=1' OR '1'='1"

# XSS attempt (should be blocked)
curl "http://localhost:8080?q=<script>alert('xss')</script>"

# Path Traversal (should be blocked)
curl "http://localhost:8080/../../etc/passwd"
```

### Test Cache

```bash
# First request (cache miss)
time curl http://localhost:8080

# Second request (cache hit - much faster)
time curl http://localhost:8080
```

## Step 4: View Metrics

### Prometheus Metrics

```bash
curl http://localhost:9090/metrics | grep muro
```

Key metrics:
- `muro_requests_total` - Total requests
- `muro_requests_blocked` - Blocked requests
- `muro_cache_hits` - Cache hits
- `muro_waf_blocked` - WAF blocks

### Grafana Dashboard

```bash
# Access Grafana
open http://localhost:3000

# Login: admin / admin
# Navigate to MURO dashboard
```

## Step 5: Configuration

Edit configuration:

```bash
# Edit config
nano config/config.toml

# Restart MURO
docker-compose restart muro
```

## What's Running?

| Service | Port | Purpose |
|---------|------|---------|
| MURO Proxy | 8080 | Main reverse proxy |
| Metrics | 9090 | Prometheus metrics |
| Redis | 6379 | Rate limiting cache |
| PostgreSQL | 5432 | Logs and analytics |
| Prometheus | 9091 | Metrics collection |
| Grafana | 3000 | Visualization |

## Next Steps

1. **Configure backends** - Point MURO to your actual application
2. **Enable TLS** - Add SSL certificates for HTTPS
3. **Tune rate limits** - Adjust based on your traffic
4. **Review logs** - Check `docker-compose logs`
5. **Set up monitoring** - Configure Prometheus alerts

## Common Tasks

### View Logs

```bash
# All logs
docker-compose logs -f

# MURO only
docker-compose logs -f muro

# Last 100 lines
docker-compose logs --tail=100 muro
```

### Restart Services

```bash
# Restart MURO
docker-compose restart muro

# Restart all
docker-compose restart

# Stop all
docker-compose down

# Start all
docker-compose up -d
```

### Check Redis

```bash
# Connect to Redis
docker-compose exec redis redis-cli

# Check rate limit keys
KEYS ratelimit:*

# Check blacklist
KEYS blacklist:*
```

### Check PostgreSQL

```bash
# Connect to PostgreSQL
docker-compose exec postgres psql -U muro -d muro

# View request logs
SELECT * FROM request_logs ORDER BY timestamp DESC LIMIT 10;

# View blocked IPs
SELECT * FROM blocked_ips ORDER BY block_count DESC;
```

## Troubleshooting

### MURO won't start

```bash
# Check logs for errors
docker-compose logs muro

# Verify config syntax
docker-compose exec muro muro --config /etc/muro/config.toml --validate
```

### Redis connection error

```bash
# Check Redis is running
docker-compose ps redis

# Restart Redis
docker-compose restart redis
```

### Can't access dashboard

```bash
# Check port mapping
docker-compose ps

# Verify MURO is listening
docker-compose exec muro netstat -tlnp
```

## Performance Testing

Run benchmark:

```bash
# Install wrk (Ubuntu)
sudo apt-get install wrk

# Run benchmark
wrk -t4 -c100 -d30s http://localhost:8080

# Or use the provided script
./scripts/benchmark.sh http://localhost:8080
```

## Security Testing

Run DDoS protection tests:

```bash
# Make script executable
chmod +x scripts/ddos-test.sh

# Run tests
./scripts/ddos-test.sh http://localhost:8080
```

## Production Deployment

For production, see:
- [Installation Guide](docs/INSTALLATION.md)
- [Configuration Guide](docs/CONFIGURATION.md)
- [Security Best Practices](docs/SECURITY.md)

## Getting Help

- 📖 [Full Documentation](README.md)
- 🐛 [Report Issues](https://github.com/yourusername/muro/issues)
- 💬 [Discord Community](https://discord.gg/muro)

## Clean Up

Remove everything:

```bash
# Stop and remove containers
docker-compose down

# Remove volumes (WARNING: deletes all data)
docker-compose down -v

# Remove images
docker-compose down --rmi all
```

---

**Congratulations! MURO is protecting your traffic! 🛡️**
