use std::net::IpAddr;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Common error types for the MURO system
#[derive(Debug, thiserror::Error)]
pub enum MuroError {
    #[error("Rate limit exceeded")]
    RateLimitExceeded,

    #[error("Blocked by WAF: {0}")]
    WafBlocked(String),

    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    #[error("Backend error: {0}")]
    BackendError(String),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

/// Request metadata for tracking and analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestMetadata {
    pub id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub client_ip: IpAddr,
    pub method: String,
    pub path: String,
    pub user_agent: Option<String>,
    pub referrer: Option<String>,
    pub country_code: Option<String>,
    pub asn: Option<u32>,
}

impl RequestMetadata {
    pub fn new(client_ip: IpAddr, method: String, path: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            client_ip,
            method,
            path,
            user_agent: None,
            referrer: None,
            country_code: None,
            asn: None,
        }
    }
}

/// Threat score for requests (0-100, higher is more suspicious)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ThreatScore(u8);

impl ThreatScore {
    pub fn new(score: u8) -> Self {
        Self(score.min(100))
    }

    pub fn value(&self) -> u8 {
        self.0
    }

    pub fn is_low_risk(&self) -> bool {
        self.0 < 30
    }

    pub fn is_medium_risk(&self) -> bool {
        self.0 >= 30 && self.0 < 70
    }

    pub fn is_high_risk(&self) -> bool {
        self.0 >= 70
    }
}

/// Statistics for monitoring
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stats {
    pub requests_total: u64,
    pub requests_blocked: u64,
    pub requests_allowed: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
}

impl Stats {
    pub fn block_rate(&self) -> f64 {
        if self.requests_total == 0 {
            0.0
        } else {
            (self.requests_blocked as f64 / self.requests_total as f64) * 100.0
        }
    }
}

/// Configuration for backend servers
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Backend {
    pub host: String,
    pub port: u16,
    pub protocol: Protocol,
    pub weight: u32,
    pub health_check_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    Http,
    Https,
}

/// Load balancing algorithm
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadBalancingAlgorithm {
    RoundRobin,
    LeastConnections,
    IpHash,
    Random,
}

pub mod metrics {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub struct Counter {
        value: AtomicU64,
    }

    impl Counter {
        pub fn new() -> Self {
            Self {
                value: AtomicU64::new(0),
            }
        }

        pub fn inc(&self) {
            self.value.fetch_add(1, Ordering::Relaxed);
        }

        pub fn add(&self, n: u64) {
            self.value.fetch_add(n, Ordering::Relaxed);
        }

        pub fn get(&self) -> u64 {
            self.value.load(Ordering::Relaxed)
        }

        pub fn reset(&self) -> u64 {
            self.value.swap(0, Ordering::Relaxed)
        }
    }

    impl Default for Counter {
        fn default() -> Self {
            Self::new()
        }
    }
}
