-- MURO Database Schema
-- For storing request logs and analytics

CREATE TABLE IF NOT EXISTS request_logs (
    id BIGSERIAL PRIMARY KEY,
    timestamp TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    client_ip INET NOT NULL,
    method VARCHAR(10) NOT NULL,
    path TEXT NOT NULL,
    query_string TEXT,
    user_agent TEXT,
    referer TEXT,
    status_code INTEGER NOT NULL,
    response_time_ms INTEGER,
    bytes_sent BIGINT,
    bytes_received BIGINT,
    blocked BOOLEAN NOT NULL DEFAULT FALSE,
    block_reason VARCHAR(50),
    threat_score INTEGER,
    backend_name VARCHAR(100)
);

-- Index for fast queries
CREATE INDEX IF NOT EXISTS idx_request_logs_timestamp ON request_logs(timestamp DESC);
CREATE INDEX IF NOT EXISTS idx_request_logs_client_ip ON request_logs(client_ip);
CREATE INDEX IF NOT EXISTS idx_request_logs_blocked ON request_logs(blocked) WHERE blocked = TRUE;

-- Table for blocked IPs
CREATE TABLE IF NOT EXISTS blocked_ips (
    id SERIAL PRIMARY KEY,
    ip_address INET NOT NULL UNIQUE,
    first_blocked_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_blocked_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    block_count INTEGER NOT NULL DEFAULT 1,
    reason VARCHAR(100),
    auto_unblock_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_blocked_ips_ip ON blocked_ips(ip_address);

-- Table for attack patterns
CREATE TABLE IF NOT EXISTS attack_patterns (
    id SERIAL PRIMARY KEY,
    timestamp TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    pattern_type VARCHAR(50) NOT NULL,
    source_ip INET NOT NULL,
    target_path TEXT,
    payload TEXT,
    severity VARCHAR(20)
);

CREATE INDEX IF NOT EXISTS idx_attack_patterns_timestamp ON attack_patterns(timestamp DESC);
CREATE INDEX IF NOT EXISTS idx_attack_patterns_type ON attack_patterns(pattern_type);

-- Create hypertable for TimescaleDB (if using TimescaleDB)
-- SELECT create_hypertable('request_logs', 'timestamp', if_not_exists => TRUE);

-- Grant permissions
GRANT ALL PRIVILEGES ON ALL TABLES IN SCHEMA public TO muro;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO muro;
