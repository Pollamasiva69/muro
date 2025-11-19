#!/bin/bash
set -e

echo "🛡️  MURO Installation Script"
echo "================================"
echo ""

# Check if running as root
if [ "$EUID" -ne 0 ]; then
    echo "Please run as root (use sudo)"
    exit 1
fi

# Detect OS
if [ -f /etc/os-release ]; then
    . /etc/os-release
    OS=$ID
else
    echo "Cannot detect OS"
    exit 1
fi

echo "Detected OS: $OS"
echo ""

# Install dependencies
echo "Installing dependencies..."
case $OS in
    ubuntu|debian)
        apt-get update
        apt-get install -y curl git build-essential pkg-config libssl-dev redis-server postgresql
        ;;
    centos|rhel|fedora)
        yum install -y curl git gcc gcc-c++ make openssl-devel redis postgresql-server
        ;;
    arch)
        pacman -Sy --noconfirm curl git base-devel openssl redis postgresql
        ;;
    *)
        echo "Unsupported OS: $OS"
        exit 1
        ;;
esac

# Install Rust if not already installed
if ! command -v cargo &> /dev/null; then
    echo "Installing Rust..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    source $HOME/.cargo/env
else
    echo "Rust already installed"
fi

# Create muro user
if ! id -u muro &> /dev/null; then
    echo "Creating muro user..."
    useradd -r -s /bin/false muro
fi

# Create directories
echo "Creating directories..."
mkdir -p /etc/muro
mkdir -p /var/log/muro
mkdir -p /opt/muro

# Build MURO
echo "Building MURO..."
cd "$(dirname "$0")/.."
cargo build --release

# Install binary
echo "Installing binary..."
cp target/release/muro /usr/local/bin/muro
chmod +x /usr/local/bin/muro

# Install configuration
echo "Installing configuration..."
cp config/config.toml /etc/muro/config.toml

# Set permissions
chown -R muro:muro /etc/muro /var/log/muro /opt/muro

# Install systemd service
echo "Installing systemd service..."
cp scripts/muro.service /etc/systemd/system/muro.service
systemctl daemon-reload

# Start Redis
echo "Starting Redis..."
systemctl enable redis
systemctl start redis

# Initialize PostgreSQL
echo "Initializing PostgreSQL..."
if [ "$OS" = "centos" ] || [ "$OS" = "rhel" ] || [ "$OS" = "fedora" ]; then
    postgresql-setup --initdb
fi
systemctl enable postgresql
systemctl start postgresql

# Create database
sudo -u postgres psql -c "CREATE DATABASE muro;" || true
sudo -u postgres psql -c "CREATE USER muro WITH PASSWORD 'muro';" || true
sudo -u postgres psql -c "GRANT ALL PRIVILEGES ON DATABASE muro TO muro;" || true

echo ""
echo "✅ Installation complete!"
echo ""
echo "To start MURO:"
echo "  systemctl start muro"
echo ""
echo "To enable auto-start on boot:"
echo "  systemctl enable muro"
echo ""
echo "To view logs:"
echo "  journalctl -u muro -f"
echo ""
echo "Configuration file: /etc/muro/config.toml"
echo "Dashboard: http://localhost:8080/dashboard"
echo "Metrics: http://localhost:9090/metrics"
