use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use dashmap::DashMap;
use http::{HeaderMap, StatusCode};
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

/// HTTP cache implementation with compression support
pub struct HttpCache {
    store: Arc<DashMap<CacheKey, CacheEntry>>,
    config: CacheConfig,
    stats: Arc<CacheStats>,
}

#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Maximum cache size in bytes
    pub max_size: usize,
    /// Default TTL in seconds
    pub default_ttl: u64,
    /// Enable compression
    pub enable_compression: bool,
    /// Minimum size for compression (bytes)
    pub compression_min_size: usize,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            max_size: 1024 * 1024 * 1024, // 1GB
            default_ttl: 300,             // 5 minutes
            enable_compression: true,
            compression_min_size: 1024,   // 1KB
        }
    }
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
struct CacheKey {
    method: String,
    path: String,
    query: String,
    vary_headers: String,
}

impl CacheKey {
    fn new(method: &str, path: &str, query: &str, vary_headers: &str) -> Self {
        Self {
            method: method.to_string(),
            path: path.to_string(),
            query: query.to_string(),
            vary_headers: vary_headers.to_string(),
        }
    }

    fn to_hash(&self) -> u64 {
        use xxhash_rust::xxh3::xxh3_64;
        let data = format!("{}:{}:{}:{}", self.method, self.path, self.query, self.vary_headers);
        xxh3_64(data.as_bytes())
    }
}

#[derive(Debug, Clone)]
struct CacheEntry {
    status: u16,
    headers: Vec<(String, String)>,
    body: Bytes,
    compressed: bool,
    created_at: Instant,
    ttl: Duration,
    size: usize,
    hits: u64,
}

impl CacheEntry {
    fn is_expired(&self) -> bool {
        self.created_at.elapsed() > self.ttl
    }
}

#[derive(Debug, Default)]
pub struct CacheStats {
    hits: std::sync::atomic::AtomicU64,
    misses: std::sync::atomic::AtomicU64,
    size: std::sync::atomic::AtomicUsize,
    entries: std::sync::atomic::AtomicUsize,
}

impl CacheStats {
    pub fn hit(&self) {
        self.hits.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn miss(&self) {
        self.misses.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn get_hit_rate(&self) -> f64 {
        let hits = self.hits.load(std::sync::atomic::Ordering::Relaxed);
        let misses = self.misses.load(std::sync::atomic::Ordering::Relaxed);
        let total = hits + misses;

        if total == 0 {
            0.0
        } else {
            (hits as f64 / total as f64) * 100.0
        }
    }

    pub fn get_stats(&self) -> CacheStatsSnapshot {
        CacheStatsSnapshot {
            hits: self.hits.load(std::sync::atomic::Ordering::Relaxed),
            misses: self.misses.load(std::sync::atomic::Ordering::Relaxed),
            size: self.size.load(std::sync::atomic::Ordering::Relaxed),
            entries: self.entries.load(std::sync::atomic::Ordering::Relaxed),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStatsSnapshot {
    pub hits: u64,
    pub misses: u64,
    pub size: usize,
    pub entries: usize,
}

impl HttpCache {
    pub fn new(config: CacheConfig) -> Self {
        Self {
            store: Arc::new(DashMap::new()),
            config,
            stats: Arc::new(CacheStats::default()),
        }
    }

    /// Get cached response
    pub fn get(
        &self,
        method: &str,
        path: &str,
        query: &str,
    ) -> Option<CachedResponse> {
        let key = CacheKey::new(method, path, query, "");

        if let Some(entry_ref) = self.store.get(&key) {
            let entry = entry_ref.value();

            if entry.is_expired() {
                drop(entry_ref);
                self.store.remove(&key);
                self.stats.miss();
                return None;
            }

            self.stats.hit();

            // Increment hit counter
            drop(entry_ref);
            if let Some(mut entry_mut) = self.store.get_mut(&key) {
                entry_mut.hits += 1;
            }

            if let Some(entry_ref) = self.store.get(&key) {
                let entry = entry_ref.value();
                let body = if entry.compressed {
                    self.decompress(&entry.body).unwrap_or_else(|_| entry.body.clone())
                } else {
                    entry.body.clone()
                };

                return Some(CachedResponse {
                    status: StatusCode::from_u16(entry.status).unwrap_or(StatusCode::OK),
                    headers: entry.headers.clone(),
                    body,
                });
            }
        }

        self.stats.miss();
        None
    }

    /// Store response in cache
    pub fn put(
        &self,
        method: &str,
        path: &str,
        query: &str,
        status: StatusCode,
        headers: &[(String, String)],
        body: Bytes,
        ttl: Option<Duration>,
    ) {
        // Don't cache non-GET requests or error responses
        if method != "GET" || !status.is_success() {
            return;
        }

        // Check if cacheable based on headers
        if !self.is_cacheable(headers) {
            return;
        }

        let key = CacheKey::new(method, path, query, "");
        let ttl = ttl.unwrap_or(Duration::from_secs(self.config.default_ttl));

        // Compress if enabled and body is large enough
        let (compressed_body, is_compressed) = if self.config.enable_compression
            && body.len() >= self.config.compression_min_size
        {
            match self.compress(&body) {
                Ok(compressed) => {
                    debug!("Compressed {} bytes to {} bytes", body.len(), compressed.len());
                    (compressed, true)
                }
                Err(_) => (body.clone(), false),
            }
        } else {
            (body.clone(), false)
        };

        let entry = CacheEntry {
            status: status.as_u16(),
            headers: headers.to_vec(),
            body: compressed_body,
            compressed: is_compressed,
            created_at: Instant::now(),
            ttl,
            size: body.len(),
            hits: 0,
        };

        let entry_size = entry.size;
        self.store.insert(key, entry);

        // Update stats
        self.stats.size.fetch_add(entry_size, std::sync::atomic::Ordering::Relaxed);
        self.stats.entries.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        // Evict if over size limit
        self.evict_if_needed();
    }

    fn is_cacheable(&self, headers: &[(String, String)]) -> bool {
        for (name, value) in headers {
            if name.eq_ignore_ascii_case("cache-control") {
                if value.contains("no-store") || value.contains("no-cache") || value.contains("private") {
                    return false;
                }
            }
        }
        true
    }

    fn compress(&self, data: &[u8]) -> anyhow::Result<Bytes> {
        use brotli::enc::BrotliEncoderParams;
        use std::io::Write;

        let mut compressed = Vec::new();
        let params = BrotliEncoderParams {
            quality: 6,
            ..Default::default()
        };

        let mut writer = brotli::CompressorWriter::with_params(&mut compressed, 4096, &params);
        writer.write_all(data)?;
        drop(writer);

        Ok(Bytes::from(compressed))
    }

    fn decompress(&self, data: &[u8]) -> anyhow::Result<Bytes> {
        use std::io::Read;

        let mut decompressed = Vec::new();
        let mut reader = brotli::Decompressor::new(data, 4096);
        reader.read_to_end(&mut decompressed)?;

        Ok(Bytes::from(decompressed))
    }

    fn evict_if_needed(&self) {
        let current_size = self.stats.size.load(std::sync::atomic::Ordering::Relaxed);

        if current_size > self.config.max_size {
            info!("Cache size {} exceeds max {}, evicting...", current_size, self.config.max_size);

            // LRU eviction: remove entries with lowest hit count
            let mut entries: Vec<_> = self.store.iter()
                .map(|entry| (entry.key().clone(), entry.value().hits, entry.value().size))
                .collect();

            entries.sort_by_key(|(_, hits, _)| *hits);

            let mut freed = 0;
            for (key, _, size) in entries.iter().take(entries.len() / 4) {
                if self.store.remove(key).is_some() {
                    freed += size;
                    self.stats.size.fetch_sub(*size, std::sync::atomic::Ordering::Relaxed);
                    self.stats.entries.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
                }
            }

            info!("Evicted {} bytes from cache", freed);
        }
    }

    /// Manually purge cache entry
    pub fn purge(&self, method: &str, path: &str, query: &str) -> bool {
        let key = CacheKey::new(method, path, query, "");
        if let Some((_, entry)) = self.store.remove(&key) {
            self.stats.size.fetch_sub(entry.size, std::sync::atomic::Ordering::Relaxed);
            self.stats.entries.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    /// Clear entire cache
    pub fn clear(&self) {
        self.store.clear();
        self.stats.size.store(0, std::sync::atomic::Ordering::Relaxed);
        self.stats.entries.store(0, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn get_stats(&self) -> CacheStatsSnapshot {
        self.stats.get_stats()
    }
}

#[derive(Debug, Clone)]
pub struct CachedResponse {
    pub status: StatusCode,
    pub headers: Vec<(String, String)>,
    pub body: Bytes,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_basic() {
        let cache = HttpCache::new(CacheConfig::default());

        let headers = vec![
            ("content-type".to_string(), "text/html".to_string()),
        ];

        // Put
        cache.put(
            "GET",
            "/test",
            "",
            StatusCode::OK,
            &headers,
            Bytes::from("Hello World"),
            None,
        );

        // Get
        let cached = cache.get("GET", "/test", "");
        assert!(cached.is_some());

        let response = cached.unwrap();
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(response.body, Bytes::from("Hello World"));
    }

    #[test]
    fn test_cache_expiration() {
        let cache = HttpCache::new(CacheConfig::default());

        let headers = vec![
            ("content-type".to_string(), "text/html".to_string()),
        ];

        // Put with 1 second TTL
        cache.put(
            "GET",
            "/test",
            "",
            StatusCode::OK,
            &headers,
            Bytes::from("Hello World"),
            Some(Duration::from_millis(100)),
        );

        // Should be cached
        assert!(cache.get("GET", "/test", "").is_some());

        // Wait for expiration
        std::thread::sleep(Duration::from_millis(150));

        // Should be expired
        assert!(cache.get("GET", "/test", "").is_none());
    }
}
