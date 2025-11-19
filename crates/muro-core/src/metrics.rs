use prometheus::{
    Counter, Gauge, Histogram, HistogramOpts, IntCounter, IntGauge, Opts, Registry,
};
use std::sync::Arc;

pub struct Metrics {
    pub requests_total: IntCounter,
    pub requests_allowed: IntCounter,
    pub requests_blocked: IntCounter,
    pub rate_limited: IntCounter,
    pub waf_blocked: IntCounter,
    pub ml_blocked: IntCounter,
    pub cache_hits: IntCounter,
    pub cache_misses: IntCounter,
    pub backend_errors: IntCounter,
    pub active_connections: IntGauge,
    pub request_duration: Histogram,
    pub registry: Registry,
}

impl Metrics {
    pub fn new() -> Arc<Self> {
        let registry = Registry::new();

        let requests_total = IntCounter::with_opts(
            Opts::new("muro_requests_total", "Total number of requests"),
        )
        .unwrap();
        registry.register(Box::new(requests_total.clone())).unwrap();

        let requests_allowed = IntCounter::with_opts(
            Opts::new("muro_requests_allowed", "Number of allowed requests"),
        )
        .unwrap();
        registry.register(Box::new(requests_allowed.clone())).unwrap();

        let requests_blocked = IntCounter::with_opts(
            Opts::new("muro_requests_blocked", "Number of blocked requests"),
        )
        .unwrap();
        registry.register(Box::new(requests_blocked.clone())).unwrap();

        let rate_limited = IntCounter::with_opts(
            Opts::new("muro_rate_limited", "Number of rate limited requests"),
        )
        .unwrap();
        registry.register(Box::new(rate_limited.clone())).unwrap();

        let waf_blocked = IntCounter::with_opts(
            Opts::new("muro_waf_blocked", "Number of WAF blocked requests"),
        )
        .unwrap();
        registry.register(Box::new(waf_blocked.clone())).unwrap();

        let ml_blocked = IntCounter::with_opts(
            Opts::new("muro_ml_blocked", "Number of ML blocked requests"),
        )
        .unwrap();
        registry.register(Box::new(ml_blocked.clone())).unwrap();

        let cache_hits = IntCounter::with_opts(
            Opts::new("muro_cache_hits", "Number of cache hits"),
        )
        .unwrap();
        registry.register(Box::new(cache_hits.clone())).unwrap();

        let cache_misses = IntCounter::with_opts(
            Opts::new("muro_cache_misses", "Number of cache misses"),
        )
        .unwrap();
        registry.register(Box::new(cache_misses.clone())).unwrap();

        let backend_errors = IntCounter::with_opts(
            Opts::new("muro_backend_errors", "Number of backend errors"),
        )
        .unwrap();
        registry.register(Box::new(backend_errors.clone())).unwrap();

        let active_connections = IntGauge::with_opts(
            Opts::new("muro_active_connections", "Number of active connections"),
        )
        .unwrap();
        registry.register(Box::new(active_connections.clone())).unwrap();

        let request_duration = Histogram::with_opts(
            HistogramOpts::new("muro_request_duration_seconds", "Request duration in seconds")
                .buckets(vec![0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0]),
        )
        .unwrap();
        registry.register(Box::new(request_duration.clone())).unwrap();

        Arc::new(Self {
            requests_total,
            requests_allowed,
            requests_blocked,
            rate_limited,
            waf_blocked,
            ml_blocked,
            cache_hits,
            cache_misses,
            backend_errors,
            active_connections,
            request_duration,
            registry,
        })
    }

    pub fn gather(&self) -> Vec<prometheus::proto::MetricFamily> {
        self.registry.gather()
    }
}

impl Default for Metrics {
    fn default() -> Self {
        *Self::new()
    }
}
