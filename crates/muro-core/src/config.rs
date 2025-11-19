use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use muro_common::LoadBalancingAlgorithm;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub backends: Vec<BackendConfig>,
    pub security: SecurityConfig,
    pub cache: CacheConfig,
    pub logging: LoggingConfig,
    pub metrics: MetricsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Listen address
    pub listen: SocketAddr,
    /// Enable TLS
    pub tls_enabled: bool,
    /// TLS certificate path
    pub tls_cert: Option<String>,
    /// TLS key path
    pub tls_key: Option<String>,
    /// Worker threads (0 = num CPUs)
    pub worker_threads: usize,
    /// Max connections
    pub max_connections: usize,
    /// Connection timeout in seconds
    pub connection_timeout: u64,
    /// Keep-alive timeout in seconds
    pub keepalive_timeout: u64,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            listen: "0.0.0.0:8080".parse().unwrap(),
            tls_enabled: false,
            tls_cert: None,
            tls_key: None,
            worker_threads: 0,
            max_connections: 100000,
            connection_timeout: 30,
            keepalive_timeout: 60,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackendConfig {
    pub name: String,
    pub address: String,
    pub port: u16,
    pub weight: u32,
    pub max_connections: usize,
    pub health_check_interval: u64,
    pub health_check_path: String,
    pub health_check_timeout: u64,
}

impl Default for BackendConfig {
    fn default() -> Self {
        Self {
            name: "backend-1".to_string(),
            address: "127.0.0.1".to_string(),
            port: 8081,
            weight: 1,
            max_connections: 1000,
            health_check_interval: 10,
            health_check_path: "/health".to_string(),
            health_check_timeout: 5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    pub waf_enabled: bool,
    pub rate_limiting_enabled: bool,
    pub ml_enabled: bool,
    pub redis_url: String,
    pub rate_limit_requests_per_minute: u32,
    pub rate_limit_burst: u32,
    pub block_duration_seconds: u64,
    pub threat_score_threshold: u8,
    pub challenge_enabled: bool,
    pub whitelist_ips: Vec<String>,
    pub blacklist_ips: Vec<String>,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            waf_enabled: true,
            rate_limiting_enabled: true,
            ml_enabled: true,
            redis_url: "redis://127.0.0.1:6379".to_string(),
            rate_limit_requests_per_minute: 60,
            rate_limit_burst: 10,
            block_duration_seconds: 300,
            threat_score_threshold: 70,
            challenge_enabled: false,
            whitelist_ips: Vec::new(),
            blacklist_ips: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    pub enabled: bool,
    pub max_size_mb: usize,
    pub default_ttl_seconds: u64,
    pub compression_enabled: bool,
    pub compression_min_size: usize,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_size_mb: 1024,
            default_ttl_seconds: 300,
            compression_enabled: true,
            compression_min_size: 1024,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
    pub format: LogFormat,
    pub output: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum LogFormat {
    Json,
    Pretty,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            format: LogFormat::Json,
            output: "stdout".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsConfig {
    pub enabled: bool,
    pub listen: SocketAddr,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            listen: "0.0.0.0:9090".parse().unwrap(),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig::default(),
            backends: vec![BackendConfig::default()],
            security: SecurityConfig::default(),
            cache: CacheConfig::default(),
            logging: LoggingConfig::default(),
            metrics: MetricsConfig::default(),
        }
    }
}

impl Config {
    pub fn from_file(path: &str) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn save_to_file(&self, path: &str) -> anyhow::Result<()> {
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }
}
