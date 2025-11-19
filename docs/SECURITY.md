# Security Best Practices

Security recommendations for deploying MURO in production.

## General Security

### 1. Run as Non-Root User

MURO should never run as root:

```bash
# Create dedicated user
sudo useradd -r -s /bin/false muro

# Set ownership
sudo chown -R muro:muro /etc/muro /var/log/muro
```

### 2. File Permissions

```bash
# Config files: readable only by muro user
sudo chmod 600 /etc/muro/config.toml
sudo chown muro:muro /etc/muro/config.toml

# TLS keys: strict permissions
sudo chmod 600 /etc/muro/*.key
sudo chmod 644 /etc/muro/*.crt
```

### 3. System Hardening

Enable systemd security features in `muro.service`:

```ini
[Service]
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadOnlyPaths=/
ReadWritePaths=/var/log/muro
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
```

## Network Security

### 1. Firewall Configuration

Use `iptables` or `ufw`:

```bash
# Allow only necessary ports
sudo ufw default deny incoming
sudo ufw default allow outgoing
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp
sudo ufw allow from 10.0.0.0/8 to any port 9090  # Metrics
sudo ufw enable
```

### 2. Rate Limiting at Network Level

Additional protection with `iptables`:

```bash
# Limit new connections per IP
iptables -A INPUT -p tcp --dport 80 -m state --state NEW \
    -m recent --set
iptables -A INPUT -p tcp --dport 80 -m state --state NEW \
    -m recent --update --seconds 60 --hitcount 20 -j DROP
```

### 3. SYN Flood Protection

```bash
# Enable SYN cookies
echo 1 > /proc/sys/net/ipv4/tcp_syncookies

# Reduce SYN-RECEIVED timeout
echo 3 > /proc/sys/net/ipv4/tcp_synack_retries
```

## TLS/SSL Security

### 1. Strong Ciphers

MURO uses Rustls with modern cipher suites. Ensure you're using TLS 1.3:

```toml
[server]
tls_enabled = true
tls_cert = "/etc/muro/fullchain.pem"
tls_key = "/etc/muro/privkey.pem"
```

### 2. Certificate Management

**Use Let's Encrypt for free certificates:**

```bash
# Install certbot
sudo apt-get install certbot

# Get certificate
sudo certbot certonly --standalone -d yourdomain.com

# Configure MURO
[server]
tls_cert = "/etc/letsencrypt/live/yourdomain.com/fullchain.pem"
tls_key = "/etc/letsencrypt/live/yourdomain.com/privkey.pem"
```

**Auto-renewal:**

```bash
# Add to crontab
0 0 * * * certbot renew --quiet && systemctl reload muro
```

### 3. HSTS Headers

Add HSTS to backend responses for additional security.

## Application Security

### 1. WAF Configuration

Enable all WAF protection:

```toml
[security]
waf_enabled = true
```

Customize rules for your application:
- Review default rules in `crates/muro-waf/src/lib.rs`
- Add custom patterns for your attack surface
- Monitor blocked requests and adjust

### 2. Rate Limiting

Set appropriate limits:

```toml
[security]
rate_limiting_enabled = true
rate_limit_requests_per_minute = 100  # Adjust based on legitimate traffic
rate_limit_burst = 20
block_duration_seconds = 300
```

**Per-endpoint rate limiting:**

Implement in application code or use MURO's path-based limiting.

### 3. IP Filtering

**Whitelist known good IPs:**

```toml
[security]
whitelist_ips = [
    "10.0.0.0/8",      # Internal network
    "203.0.113.5",     # Office IP
]
```

**Blacklist known bad actors:**

```toml
blacklist_ips = [
    "192.0.2.100",
    "198.51.100.0/24",
]
```

**Automate with threat intelligence:**

```bash
# Download threat feed
curl https://threatfeed.example.com/ips.txt | \
    while read ip; do
        redis-cli SET "blacklist:$ip" 1 EX 86400
    done
```

## Redis Security

### 1. Authentication

Enable Redis authentication:

```bash
# In redis.conf
requirepass your-strong-password
```

```toml
# In MURO config
[security]
redis_url = "redis://:your-strong-password@127.0.0.1:6379"
```

### 2. Network Isolation

Bind Redis to localhost only:

```bash
# In redis.conf
bind 127.0.0.1
```

### 3. Disable Dangerous Commands

```bash
# In redis.conf
rename-command FLUSHDB ""
rename-command FLUSHALL ""
rename-command KEYS ""
rename-command CONFIG ""
```

## PostgreSQL Security

### 1. Strong Passwords

```sql
ALTER USER muro WITH PASSWORD 'very-strong-random-password';
```

### 2. Network Access

Restrict in `pg_hba.conf`:

```
# Only local connections
local   muro    muro                    md5
host    muro    muro    127.0.0.1/32    md5
```

### 3. SSL Connections

```
# Require SSL
hostssl muro    muro    10.0.0.0/8      md5
```

## Monitoring & Alerting

### 1. Security Monitoring

Monitor these metrics:

```promql
# High block rate
rate(muro_requests_blocked[5m]) > 100

# Unusual traffic spike
rate(muro_requests_total[5m]) > 10000

# Backend errors
rate(muro_backend_errors[5m]) > 10
```

### 2. Log Analysis

Analyze structured logs:

```bash
# Top blocked IPs
journalctl -u muro | jq 'select(.level=="WARN") | .client_ip' | \
    sort | uniq -c | sort -rn | head -10

# WAF triggers
journalctl -u muro | jq 'select(.message | contains("WAF")) | .rule_id' | \
    sort | uniq -c | sort -rn
```

### 3. Alerting

Set up alerts with Prometheus Alertmanager:

```yaml
# alert.rules
groups:
- name: muro
  rules:
  - alert: HighBlockRate
    expr: rate(muro_requests_blocked[5m]) > 1000
    for: 5m
    labels:
      severity: warning
    annotations:
      summary: High request block rate

  - alert: MuroDown
    expr: up{job="muro"} == 0
    for: 1m
    labels:
      severity: critical
    annotations:
      summary: MURO is down
```

## Incident Response

### 1. During Attack

**Identify attack source:**

```bash
# Top requesting IPs
journalctl -u muro | jq '.client_ip' | sort | uniq -c | sort -rn | head

# Check Redis for rate-limited IPs
redis-cli --scan --pattern "ratelimit:*"
```

**Block attackers:**

```bash
# Temporary block via Redis
redis-cli SET "blacklist:192.0.2.100" 1 EX 3600

# Permanent block via iptables
iptables -A INPUT -s 192.0.2.100 -j DROP
```

**Increase defenses:**

```toml
# Temporarily stricter limits
rate_limit_requests_per_minute = 10
threat_score_threshold = 50
```

### 2. Post-Incident

1. **Review logs** to understand attack vector
2. **Update WAF rules** if new patterns detected
3. **Document** incident and response
4. **Update** security configurations
5. **Test** that legitimate traffic still works

## Security Checklist

- [ ] Running as non-root user
- [ ] Strict file permissions on configs and keys
- [ ] Firewall configured (only necessary ports open)
- [ ] TLS enabled with strong ciphers
- [ ] SSL certificates valid and auto-renewing
- [ ] WAF enabled with appropriate rules
- [ ] Rate limiting configured
- [ ] IP whitelist/blacklist configured
- [ ] Redis authentication enabled
- [ ] Redis network isolated
- [ ] PostgreSQL with strong password
- [ ] PostgreSQL network access restricted
- [ ] Monitoring and alerting configured
- [ ] Log analysis automated
- [ ] Incident response plan documented
- [ ] Regular security audits scheduled
- [ ] Backups configured
- [ ] Disaster recovery plan in place

## Security Auditing

### Regular Tasks

**Weekly:**
- Review blocked request logs
- Check for new CVEs in dependencies
- Monitor unusual traffic patterns

**Monthly:**
- Rotate credentials
- Review and update WAF rules
- Test incident response procedures
- Audit user access

**Quarterly:**
- Security penetration testing
- Review and update security policies
- Dependency updates
- Performance and security optimization

## Compliance

### GDPR

- Anonymize IP addresses in logs if needed
- Implement data retention policies
- Provide data deletion capabilities

### PCI DSS

- Ensure TLS 1.3 for payment traffic
- Log all access to payment systems
- Regular security testing
- Network segmentation

## Reporting Security Issues

**Found a vulnerability?**

Please report to: security@yourdomain.com

**Do not:**
- Create public GitHub issues for vulnerabilities
- Disclose publicly before patch is available

**Include:**
- Vulnerability description
- Steps to reproduce
- Impact assessment
- Suggested fix (if any)

We aim to respond within 24 hours and patch critical issues within 7 days.

## Further Reading

- [OWASP Top 10](https://owasp.org/www-project-top-ten/)
- [CIS Benchmarks](https://www.cisecurity.org/cis-benchmarks/)
- [NIST Cybersecurity Framework](https://www.nist.gov/cyberframework)

---

**Security is a continuous process, not a one-time setup.**
