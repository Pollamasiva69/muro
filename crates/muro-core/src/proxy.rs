use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, Method, Request, Response, StatusCode, Uri};
use http_body_util::{BodyExt, Empty, Full};
use hyper::body::Incoming;
use tokio::time::timeout;
use tracing::{debug, error, info, warn};

use muro_cache::HttpCache;
use muro_common::{MuroError, RequestMetadata, ThreatScore};
use muro_ml::{RequestFeatures, TrafficClassifier};
use muro_ratelimit::RateLimiter;
use muro_waf::WafEngine;

use crate::backend::BackendPool;
use crate::metrics::Metrics;

pub struct ProxyHandler {
    pub backend_pool: Arc<BackendPool>,
    pub waf: Arc<WafEngine>,
    pub rate_limiter: Option<Arc<RateLimiter>>,
    pub classifier: Arc<TrafficClassifier>,
    pub cache: Arc<HttpCache>,
    pub metrics: Arc<Metrics>,
    pub config: ProxyConfig,
}

#[derive(Debug, Clone)]
pub struct ProxyConfig {
    pub waf_enabled: bool,
    pub rate_limiting_enabled: bool,
    pub ml_enabled: bool,
    pub cache_enabled: bool,
    pub threat_score_threshold: u8,
    pub backend_timeout: Duration,
}

impl ProxyHandler {
    pub fn new(
        backend_pool: Arc<BackendPool>,
        waf: Arc<WafEngine>,
        rate_limiter: Option<Arc<RateLimiter>>,
        classifier: Arc<TrafficClassifier>,
        cache: Arc<HttpCache>,
        metrics: Arc<Metrics>,
        config: ProxyConfig,
    ) -> Self {
        Self {
            backend_pool,
            waf,
            rate_limiter,
            classifier,
            cache,
            metrics,
            config,
        }
    }

    pub async fn handle_request(
        &self,
        req: Request<Incoming>,
        client_addr: SocketAddr,
    ) -> Result<Response<Full<Bytes>>, MuroError> {
        let start = std::time::Instant::now();
        self.metrics.requests_total.inc();

        let client_ip = client_addr.ip();
        let method = req.method().clone();
        let uri = req.uri().clone();
        let headers = req.headers().clone();

        debug!("Incoming request: {} {} from {}", method, uri, client_ip);

        // Create request metadata
        let metadata = RequestMetadata::new(
            client_ip,
            method.to_string(),
            uri.path().to_string(),
        );

        // Step 1: Rate Limiting
        if self.config.rate_limiting_enabled {
            if let Some(ref limiter) = self.rate_limiter {
                match limiter.is_whitelisted(client_ip).await {
                    Ok(true) => {
                        debug!("IP {} is whitelisted, skipping checks", client_ip);
                    }
                    _ => {
                        // Check blacklist
                        match limiter.is_blacklisted(client_ip).await {
                            Ok(true) => {
                                self.metrics.requests_blocked.inc();
                                warn!("Blocked blacklisted IP: {}", client_ip);
                                return Ok(self.error_response(
                                    StatusCode::FORBIDDEN,
                                    "Access Denied",
                                ));
                            }
                            _ => {}
                        }

                        // Check rate limit
                        match limiter.check_ip(client_ip).await {
                            Ok(false) => {
                                self.metrics.requests_blocked.inc();
                                self.metrics.rate_limited.inc();
                                warn!("Rate limited: {}", client_ip);
                                return Ok(self.error_response(
                                    StatusCode::TOO_MANY_REQUESTS,
                                    "Rate Limit Exceeded",
                                ));
                            }
                            Err(e) => {
                                error!("Rate limiter error: {}", e);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        // Step 2: WAF Check
        if self.config.waf_enabled {
            let path = uri.path();
            let query = uri.query().unwrap_or("");
            let header_map = self.headers_to_hashmap(&headers);

            let waf_result = self.waf.analyze_request(
                method.as_str(),
                path,
                query,
                &header_map,
                None, // Body analysis would require buffering
            );

            if waf_result.blocked {
                self.metrics.requests_blocked.inc();
                self.metrics.waf_blocked.inc();
                warn!("WAF blocked request from {}: score={}, rules={:?}",
                    client_ip, waf_result.threat_score.value(), waf_result.matched_rules);
                return Ok(self.error_response(
                    StatusCode::FORBIDDEN,
                    "Request Blocked by WAF",
                ));
            }
        }

        // Step 3: ML Classification
        let mut threat_score = ThreatScore::new(0);
        if self.config.ml_enabled {
            let user_agent = headers
                .get("user-agent")
                .and_then(|v| v.to_str().ok());

            // Create basic features (in production, collect from session history)
            let features = RequestFeatures {
                request_rate: 1.0,
                unique_paths_ratio: 0.5,
                avg_session_duration: 10.0,
                requests_per_session: 5.0,
                has_user_agent: user_agent.is_some(),
                has_referer: headers.contains_key("referer"),
                has_cookie: headers.contains_key("cookie"),
                header_count: headers.len(),
                header_order_entropy: 2.0,
                avg_payload_size: 1024.0,
                path_depth: uri.path().split('/').count(),
                query_params_count: uri.query().map(|q| q.split('&').count()).unwrap_or(0),
                request_interval_variance: 0.3,
                time_of_day_pattern: 0.5,
            };

            let classification = self.classifier.classify_request(user_agent, &features);
            threat_score = classification.threat_score;

            if threat_score.value() >= self.config.threat_score_threshold {
                self.metrics.requests_blocked.inc();
                self.metrics.ml_blocked.inc();
                warn!("ML classifier blocked request from {}: score={}, bot={}",
                    client_ip, threat_score.value(), classification.is_bot);
                return Ok(self.error_response(
                    StatusCode::FORBIDDEN,
                    "Suspicious Activity Detected",
                ));
            }
        }

        // Step 4: Cache Check (for GET requests only)
        if self.config.cache_enabled && method == Method::GET {
            let path = uri.path();
            let query = uri.query().unwrap_or("");

            if let Some(cached) = self.cache.get(method.as_str(), path, query) {
                self.metrics.cache_hits.inc();
                debug!("Cache hit for {} {}", method, uri);

                let mut response = Response::builder()
                    .status(cached.status)
                    .body(Full::new(cached.body))
                    .unwrap();

                for (name, value) in cached.headers {
                    response.headers_mut().insert(
                        hyper::header::HeaderName::from_bytes(name.as_bytes()).unwrap(),
                        hyper::header::HeaderValue::from_str(&value).unwrap(),
                    );
                }

                response.headers_mut().insert("x-cache", "HIT".parse().unwrap());

                let elapsed = start.elapsed();
                self.metrics.request_duration.observe(elapsed.as_secs_f64());

                return Ok(response);
            } else {
                self.metrics.cache_misses.inc();
            }
        }

        // Step 5: Forward to backend
        match self.forward_to_backend(req, &uri, &headers).await {
            Ok(response) => {
                self.metrics.requests_allowed.inc();

                // Cache successful GET responses
                if self.config.cache_enabled && method == Method::GET && response.status().is_success() {
                    let path = uri.path();
                    let query = uri.query().unwrap_or("");
                    let status = response.status();
                    let headers: Vec<_> = response.headers().iter()
                        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
                        .collect();

                    let body = response.body().clone();

                    self.cache.put(
                        method.as_str(),
                        path,
                        query,
                        status,
                        &headers,
                        body,
                        None,
                    );
                }

                let elapsed = start.elapsed();
                self.metrics.request_duration.observe(elapsed.as_secs_f64());

                Ok(response)
            }
            Err(e) => {
                self.metrics.backend_errors.inc();
                error!("Backend error: {}", e);
                Ok(self.error_response(
                    StatusCode::BAD_GATEWAY,
                    "Backend Error",
                ))
            }
        }
    }

    async fn forward_to_backend(
        &self,
        req: Request<Incoming>,
        uri: &Uri,
        headers: &HeaderMap,
    ) -> anyhow::Result<Response<Full<Bytes>>> {
        // Get a backend from the pool
        let backend = self.backend_pool.get_backend()
            .ok_or_else(|| anyhow::anyhow!("No healthy backends available"))?;

        debug!("Forwarding to backend: {}", backend.name);

        // Build backend URL
        let backend_url = format!("http://{}:{}{}",
            backend.address,
            backend.port,
            uri.path_and_query().map(|pq| pq.as_str()).unwrap_or("/")
        );

        // Create HTTP client (simplified - in production use connection pool)
        let client = hyper::Client::builder(hyper_util::rt::TokioExecutor::new()).build_http();

        // Build new request to backend
        let (parts, body) = req.into_parts();
        let body_bytes = body.collect().await?.to_bytes();

        let mut backend_req = Request::builder()
            .method(parts.method)
            .uri(&backend_url);

        // Copy headers
        for (name, value) in parts.headers.iter() {
            backend_req = backend_req.header(name, value);
        }

        // Add X-Forwarded-For header
        backend_req = backend_req.header("X-Forwarded-For", "client-ip");

        let backend_req = backend_req.body(Full::new(body_bytes))?;

        // Send request with timeout
        let response = timeout(
            self.config.backend_timeout,
            client.request(backend_req),
        ).await??;

        // Convert response
        let (parts, body) = response.into_parts();
        let body_bytes = body.collect().await?.to_bytes();

        let response = Response::from_parts(parts, Full::new(body_bytes));

        Ok(response)
    }

    fn headers_to_hashmap(&self, headers: &HeaderMap) -> HashMap<String, String> {
        headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
            .collect()
    }

    fn error_response(&self, status: StatusCode, message: &str) -> Response<Full<Bytes>> {
        let body = serde_json::json!({
            "error": message,
            "status": status.as_u16(),
        });

        Response::builder()
            .status(status)
            .header("content-type", "application/json")
            .header("x-muro-protection", "active")
            .body(Full::new(Bytes::from(body.to_string())))
            .unwrap()
    }
}
