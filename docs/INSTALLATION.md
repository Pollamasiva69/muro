# Installation Guide

Complete installation guide for MURO reverse proxy.

## Prerequisites

### System Requirements

**Minimum:**
- 2 CPU cores
- 4GB RAM
- 20GB disk space
- Linux kernel 4.4+

**Recommended for Production:**
- 8+ CPU cores
- 16GB+ RAM
- SSD storage
- Linux kernel 5.4+

### Software Dependencies

- Rust 1.75+ (for building from source)
- Redis 6.0+
- PostgreSQL 13+ (optional, for analytics)
- Docker & Docker Compose (for containerized deployment)

## Installation Methods

### Method 1: Docker Compose (Recommended)

Fastest way to get started:

```bash
# 1. Clone repository
git clone https://github.com/yourusername/muro.git
cd muro

# 2. Configure
cp config/config.toml config/config.local.toml
# Edit config/config.local.toml with your settings

# 3. Start services
docker-compose up -d

# 4. Verify
docker-compose logs -f muro
curl http://localhost:9090/metrics
```

### Method 2: Automated Script Installation

For Ubuntu/Debian systems:

```bash
# 1. Clone repository
git clone https://github.com/yourusername/muro.git
cd muro

# 2. Run installation script
sudo ./scripts/install.sh

# 3. Configure
sudo nano /etc/muro/config.toml

# 4. Start service
sudo systemctl start muro
sudo systemctl enable muro

# 5. Check status
sudo systemctl status muro
```

### Method 3: Manual Installation

#### Step 1: Install Rust

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env
```

#### Step 2: Install System Dependencies

**Ubuntu/Debian:**
```bash
sudo apt-get update
sudo apt-get install -y \
    pkg-config \
    libssl-dev \
    build-essential \
    redis-server \
    postgresql
```

**CentOS/RHEL:**
```bash
sudo yum install -y \
    gcc \
    gcc-c++ \
    make \
    openssl-devel \
    redis \
    postgresql-server
```

**Arch Linux:**
```bash
sudo pacman -Sy --noconfirm \
    base-devel \
    openssl \
    redis \
    postgresql
```

#### Step 3: Build MURO

```bash
# Clone repository
git clone https://github.com/yourusername/muro.git
cd muro

# Build release binary
cargo build --release

# Binary will be at: target/release/muro
```

#### Step 4: Configure Redis

```bash
# Start Redis
sudo systemctl start redis
sudo systemctl enable redis

# Test connection
redis-cli ping
# Should return: PONG
```

#### Step 5: Configure PostgreSQL (Optional)

```bash
# Initialize and start PostgreSQL
sudo systemctl start postgresql
sudo systemctl enable postgresql

# Create database and user
sudo -u postgres psql << EOF
CREATE DATABASE muro;
CREATE USER muro WITH PASSWORD 'your_secure_password';
GRANT ALL PRIVILEGES ON DATABASE muro TO muro;
\q
EOF

# Initialize schema
psql -U muro -d muro -f scripts/init-db.sql
```

#### Step 6: Create System User

```bash
sudo useradd -r -s /bin/false muro
sudo mkdir -p /etc/muro /var/log/muro /opt/muro
sudo chown -R muro:muro /etc/muro /var/log/muro /opt/muro
```

#### Step 7: Install Binary and Config

```bash
# Install binary
sudo cp target/release/muro /usr/local/bin/
sudo chmod +x /usr/local/bin/muro

# Generate default config
muro --generate-config
sudo mv config.toml /etc/muro/

# Edit configuration
sudo nano /etc/muro/config.toml
```

#### Step 8: Install Systemd Service

```bash
sudo cp scripts/muro.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable muro
sudo systemctl start muro
```

#### Step 9: Verify Installation

```bash
# Check service status
sudo systemctl status muro

# Check logs
sudo journalctl -u muro -f

# Test endpoints
curl http://localhost:8080/
curl http://localhost:9090/metrics
```

## Post-Installation

### Configure Firewall

```bash
# Allow HTTP/HTTPS traffic
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp

# Allow metrics (restrict to monitoring network)
sudo ufw allow from 10.0.0.0/8 to any port 9090
```

### SSL/TLS Certificates

#### Option 1: Let's Encrypt (Coming Soon)

```bash
# MURO will support automatic Let's Encrypt in future release
```

#### Option 2: Self-Signed Certificates

```bash
# Generate self-signed certificate
openssl req -x509 -newkey rsa:4096 -nodes \
    -keyout /etc/muro/server.key \
    -out /etc/muro/server.crt \
    -days 365 \
    -subj "/CN=yourdomain.com"

# Update config.toml
[server]
tls_enabled = true
tls_cert = "/etc/muro/server.crt"
tls_key = "/etc/muro/server.key"
```

#### Option 3: Custom Certificates

```bash
# Copy your certificates
sudo cp your-cert.crt /etc/muro/server.crt
sudo cp your-key.key /etc/muro/server.key
sudo chown muro:muro /etc/muro/server.*
sudo chmod 600 /etc/muro/server.key
```

### Optimization

#### System Limits

Add to `/etc/security/limits.conf`:

```
muro soft nofile 1048576
muro hard nofile 1048576
```

#### Kernel Parameters

Add to `/etc/sysctl.conf`:

```
# Increase connection tracking table size
net.netfilter.nf_conntrack_max = 1048576

# TCP optimizations
net.ipv4.tcp_max_syn_backlog = 8192
net.core.somaxconn = 8192
net.core.netdev_max_backlog = 8192

# Increase file descriptors
fs.file-max = 2097152
```

Apply changes:
```bash
sudo sysctl -p
```

## Verification Checklist

- [ ] MURO binary installed: `which muro`
- [ ] Config file exists: `ls /etc/muro/config.toml`
- [ ] Redis running: `redis-cli ping`
- [ ] Service running: `systemctl status muro`
- [ ] HTTP endpoint: `curl http://localhost:8080`
- [ ] Metrics endpoint: `curl http://localhost:9090/metrics`
- [ ] Logs visible: `journalctl -u muro`
- [ ] Dashboard accessible: Open browser to dashboard

## Troubleshooting

### Service won't start

```bash
# Check logs for errors
sudo journalctl -u muro -n 100 --no-pager

# Verify config syntax
muro --config /etc/muro/config.toml --validate

# Check permissions
ls -la /etc/muro/
ls -la /var/log/muro/
```

### Redis connection failed

```bash
# Test Redis connection
redis-cli ping

# Check Redis is listening
sudo netstat -tlnp | grep redis

# Verify URL in config
grep redis_url /etc/muro/config.toml
```

### High memory usage

```bash
# Reduce cache size in config.toml
[cache]
max_size_mb = 512  # Reduce from 1024

# Restart service
sudo systemctl restart muro
```

## Upgrading

### Docker Compose

```bash
cd muro
git pull
docker-compose down
docker-compose build
docker-compose up -d
```

### Manual Installation

```bash
cd muro
git pull
cargo build --release
sudo systemctl stop muro
sudo cp target/release/muro /usr/local/bin/
sudo systemctl start muro
```

## Uninstallation

```bash
# Stop and disable service
sudo systemctl stop muro
sudo systemctl disable muro

# Remove files
sudo rm /usr/local/bin/muro
sudo rm -rf /etc/muro
sudo rm -rf /var/log/muro
sudo rm /etc/systemd/system/muro.service

# Remove user
sudo userdel muro

# Reload systemd
sudo systemctl daemon-reload
```

## Next Steps

- [Configuration Guide](CONFIGURATION.md)
- [Security Best Practices](SECURITY.md)
- [Performance Tuning](PERFORMANCE.md)
