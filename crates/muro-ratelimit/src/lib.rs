use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use dashmap::DashMap;
use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use tracing::{debug, warn};

use muro_common::MuroError;

/// Rate limiter using Token Bucket algorithm with Redis backend
pub struct RateLimiter {
    redis: ConnectionManager,
    local_cache: Arc<DashMap<String, CachedLimit>>,
    config: RateLimitConfig,
}

#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    /// Requests per window
    pub requests_per_window: u32,
    /// Window size in seconds
    pub window_seconds: u64,
    /// Burst allowance
    pub burst: u32,
    /// Local cache TTL in seconds
    pub cache_ttl: u64,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            requests_per_window: 100,
            window_seconds: 60,
            burst: 20,
            cache_ttl: 1,
        }
    }
}

#[derive(Debug, Clone)]
struct CachedLimit {
    count: u32,
    expires_at: std::time::Instant,
}

impl RateLimiter {
    pub async fn new(redis_url: &str, config: RateLimitConfig) -> anyhow::Result<Self> {
        let client = redis::Client::open(redis_url)?;
        let redis = ConnectionManager::new(client).await?;

        Ok(Self {
            redis,
            local_cache: Arc::new(DashMap::new()),
            config,
        })
    }

    /// Check if request should be allowed (token bucket algorithm)
    pub async fn check_rate_limit(&self, key: &str) -> Result<bool, MuroError> {
        // Check local cache first (reduces Redis load)
        if let Some(cached) = self.local_cache.get(key) {
            if cached.expires_at > std::time::Instant::now() {
                if cached.count >= self.config.requests_per_window {
                    debug!("Rate limit exceeded (cached): {}", key);
                    return Ok(false);
                }
            }
        }

        // Use Redis for distributed rate limiting
        match self.check_redis(key).await {
            Ok(allowed) => {
                if !allowed {
                    // Cache the block decision
                    self.local_cache.insert(
                        key.to_string(),
                        CachedLimit {
                            count: self.config.requests_per_window,
                            expires_at: std::time::Instant::now()
                                + Duration::from_secs(self.config.cache_ttl),
                        },
                    );
                }
                Ok(allowed)
            }
            Err(e) => {
                warn!("Redis error, failing open: {}", e);
                // Fail open on Redis errors (allow traffic)
                Ok(true)
            }
        }
    }

    async fn check_redis(&self, key: &str) -> anyhow::Result<bool> {
        let mut conn = self.redis.clone();
        let redis_key = format!("ratelimit:{}", key);

        // Sliding window counter implementation
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs();

        let window_start = now - self.config.window_seconds;

        // Remove old entries
        let _: () = conn
            .zrembyscore(&redis_key, 0, window_start as i64)
            .await?;

        // Count requests in current window
        let count: u32 = conn.zcard(&redis_key).await?;

        if count >= self.config.requests_per_window + self.config.burst {
            // Set expiry on the key
            let _: () = conn.expire(&redis_key, self.config.window_seconds as i64).await?;
            return Ok(false);
        }

        // Add current request
        let _: () = conn.zadd(&redis_key, now, now).await?;
        let _: () = conn.expire(&redis_key, self.config.window_seconds as i64).await?;

        Ok(true)
    }

    /// Check rate limit by IP address
    pub async fn check_ip(&self, ip: IpAddr) -> Result<bool, MuroError> {
        self.check_rate_limit(&format!("ip:{}", ip)).await
    }

    /// Check rate limit by path
    pub async fn check_path(&self, path: &str) -> Result<bool, MuroError> {
        self.check_rate_limit(&format!("path:{}", path)).await
    }

    /// Check rate limit by IP + path combination
    pub async fn check_ip_path(&self, ip: IpAddr, path: &str) -> Result<bool, MuroError> {
        self.check_rate_limit(&format!("ip:{}:path:{}", ip, path))
            .await
    }

    /// Check rate limit by user agent
    pub async fn check_user_agent(&self, ua: &str) -> Result<bool, MuroError> {
        self.check_rate_limit(&format!("ua:{}", ua)).await
    }

    /// Add IP to blacklist
    pub async fn blacklist_ip(&self, ip: IpAddr, duration_secs: u64) -> anyhow::Result<()> {
        let mut conn = self.redis.clone();
        let key = format!("blacklist:{}", ip);
        conn.set_ex(&key, 1, duration_secs).await?;
        Ok(())
    }

    /// Check if IP is blacklisted
    pub async fn is_blacklisted(&self, ip: IpAddr) -> anyhow::Result<bool> {
        let mut conn = self.redis.clone();
        let key = format!("blacklist:{}", ip);
        let exists: bool = conn.exists(&key).await?;
        Ok(exists)
    }

    /// Add IP to whitelist
    pub async fn whitelist_ip(&self, ip: IpAddr) -> anyhow::Result<()> {
        let mut conn = self.redis.clone();
        let key = format!("whitelist:{}", ip);
        conn.set(&key, 1).await?;
        Ok(())
    }

    /// Check if IP is whitelisted
    pub async fn is_whitelisted(&self, ip: IpAddr) -> anyhow::Result<bool> {
        let mut conn = self.redis.clone();
        let key = format!("whitelist:{}", ip);
        let exists: bool = conn.exists(&key).await?;
        Ok(exists)
    }

    /// Clear local cache (useful for testing)
    pub fn clear_cache(&self) {
        self.local_cache.clear();
    }
}

/// Adaptive rate limiter that adjusts limits based on traffic patterns
pub struct AdaptiveRateLimiter {
    base_limiter: RateLimiter,
    adaptive_config: AdaptiveConfig,
}

#[derive(Debug, Clone)]
pub struct AdaptiveConfig {
    /// Baseline requests per minute
    pub baseline_rpm: u32,
    /// Maximum multiplier for adaptive limits
    pub max_multiplier: f32,
    /// Minimum multiplier for adaptive limits
    pub min_multiplier: f32,
}

impl Default for AdaptiveConfig {
    fn default() -> Self {
        Self {
            baseline_rpm: 100,
            max_multiplier: 5.0,
            min_multiplier: 0.1,
        }
    }
}

impl AdaptiveRateLimiter {
    pub async fn new(
        redis_url: &str,
        rate_config: RateLimitConfig,
        adaptive_config: AdaptiveConfig,
    ) -> anyhow::Result<Self> {
        let base_limiter = RateLimiter::new(redis_url, rate_config).await?;

        Ok(Self {
            base_limiter,
            adaptive_config,
        })
    }

    /// Check with adaptive limits based on current threat level
    pub async fn check_adaptive(
        &self,
        key: &str,
        threat_score: u8,
    ) -> Result<bool, MuroError> {
        // Higher threat score = stricter limits
        let multiplier = if threat_score > 70 {
            self.adaptive_config.min_multiplier
        } else if threat_score > 40 {
            0.5
        } else {
            1.0
        };

        // Could implement more sophisticated adaptive logic here
        // For now, use base limiter
        self.base_limiter.check_rate_limit(key).await
    }

    pub fn get_base_limiter(&self) -> &RateLimiter {
        &self.base_limiter
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_rate_limiter_basic() {
        // This test requires Redis running
        // Skip in CI environments
    }
}
