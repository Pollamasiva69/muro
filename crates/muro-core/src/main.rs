mod backend;
mod config;
mod metrics;
mod proxy;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use tracing::{error, info, warn};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use muro_cache::{CacheConfig as MuroCacheConfig, HttpCache};
use muro_ml::TrafficClassifier;
use muro_ratelimit::{RateLimitConfig, RateLimiter};
use muro_waf::WafEngine;

use crate::backend::BackendPool;
use crate::config::Config;
use crate::metrics::Metrics;
use crate::proxy::{ProxyConfig, ProxyHandler};

#[derive(Parser, Debug)]
#[command(name = "muro")]
#[command(about = "MURO - Multi-layer Universal Reverse-proxy Overwatch", long_about = None)]
struct Args {
    /// Configuration file path
    #[arg(short, long, default_value = "config.toml")]
    config: String,

    /// Generate default configuration file
    #[arg(long)]
    generate_config: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    // Generate config if requested
    if args.generate_config {
        let config = Config::default();
        config.save_to_file(&args.config)?;
        println!("Generated default configuration: {}", args.config);
        return Ok(());
    }

    // Load configuration
    let config = Config::from_file(&args.config)
        .unwrap_or_else(|e| {
            warn!("Failed to load config: {}, using defaults", e);
            Config::default()
        });

    // Initialize logging
    init_logging(&config);

    info!("Starting MURO - Multi-layer Universal Reverse-proxy Overwatch");
    info!("Configuration loaded from: {}", args.config);

    // Initialize components
    info!("Initializing security components...");

    // WAF
    let waf = Arc::new(WafEngine::new());
    info!("✓ WAF engine initialized with {} rules", waf.rules.len());

    // Rate Limiter
    let rate_limiter = if config.security.rate_limiting_enabled {
        match RateLimiter::new(
            &config.security.redis_url,
            RateLimitConfig {
                requests_per_window: config.security.rate_limit_requests_per_minute,
                window_seconds: 60,
                burst: config.security.rate_limit_burst,
                cache_ttl: 1,
            },
        )
        .await
        {
            Ok(limiter) => {
                info!("✓ Rate limiter initialized (Redis: {})", config.security.redis_url);
                Some(Arc::new(limiter))
            }
            Err(e) => {
                warn!("Failed to initialize rate limiter: {}", e);
                warn!("Rate limiting will be disabled");
                None
            }
        }
    } else {
        info!("Rate limiting disabled by configuration");
        None
    };

    // ML Classifier
    let classifier = Arc::new(TrafficClassifier::new());
    info!("✓ ML classifier initialized");

    // HTTP Cache
    let cache = Arc::new(HttpCache::new(MuroCacheConfig {
        max_size: config.cache.max_size_mb * 1024 * 1024,
        default_ttl: config.cache.default_ttl_seconds,
        enable_compression: config.cache.compression_enabled,
        compression_min_size: config.cache.compression_min_size,
    }));
    info!("✓ HTTP cache initialized (max: {} MB)", config.cache.max_size_mb);

    // Backend Pool
    let backend_pool = Arc::new(BackendPool::new(&config.backends));
    info!("✓ Backend pool initialized with {} backends", config.backends.len());

    // Start health checks
    backend_pool.start_health_checks(config.backends.clone());
    info!("✓ Health checks started");

    // Metrics
    let metrics = Metrics::new();
    info!("✓ Metrics initialized");

    // Create proxy handler
    let proxy_handler = Arc::new(ProxyHandler::new(
        backend_pool.clone(),
        waf,
        rate_limiter,
        classifier,
        cache,
        metrics.clone(),
        ProxyConfig {
            waf_enabled: config.security.waf_enabled,
            rate_limiting_enabled: config.security.rate_limiting_enabled,
            ml_enabled: config.security.ml_enabled,
            cache_enabled: config.cache.enabled,
            threat_score_threshold: config.security.threat_score_threshold,
            backend_timeout: Duration::from_secs(config.server.connection_timeout),
        },
    ));

    // Start metrics server
    if config.metrics.enabled {
        let metrics_clone = metrics.clone();
        let metrics_addr = config.metrics.listen;
        tokio::spawn(async move {
            if let Err(e) = start_metrics_server(metrics_addr, metrics_clone).await {
                error!("Metrics server error: {}", e);
            }
        });
        info!("✓ Metrics server started on {}", config.metrics.listen);
    }

    // Start main server
    let addr = config.server.listen;
    let listener = TcpListener::bind(addr).await?;

    info!("🚀 MURO proxy server listening on {}", addr);
    info!("Protection layers active:");
    info!("  • WAF: {}", if config.security.waf_enabled { "✓" } else { "✗" });
    info!("  • Rate Limiting: {}", if config.security.rate_limiting_enabled { "✓" } else { "✗" });
    info!("  • ML Classification: {}", if config.security.ml_enabled { "✓" } else { "✗" });
    info!("  • HTTP Cache: {}", if config.cache.enabled { "✓" } else { "✗" });

    loop {
        let (stream, client_addr) = listener.accept().await?;
        let io = TokioIo::new(stream);
        let handler = proxy_handler.clone();

        tokio::spawn(async move {
            let service = service_fn(move |req| {
                let handler = handler.clone();
                async move { handler.handle_request(req, client_addr).await }
            });

            if let Err(err) = http1::Builder::new()
                .serve_connection(io, service)
                .await
            {
                error!("Error serving connection: {:?}", err);
            }
        });
    }
}

fn init_logging(config: &Config) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(&config.logging.level));

    match config.logging.format {
        config::LogFormat::Json => {
            tracing_subscriber::registry()
                .with(filter)
                .with(tracing_subscriber::fmt::layer().json())
                .init();
        }
        config::LogFormat::Pretty => {
            tracing_subscriber::registry()
                .with(filter)
                .with(tracing_subscriber::fmt::layer().pretty())
                .init();
        }
    }
}

async fn start_metrics_server(
    addr: SocketAddr,
    metrics: Arc<Metrics>,
) -> anyhow::Result<()> {
    use hyper::{Body, Request, Response};

    let listener = TcpListener::bind(addr).await?;

    loop {
        let (stream, _) = listener.accept().await?;
        let io = TokioIo::new(stream);
        let metrics = metrics.clone();

        tokio::spawn(async move {
            let service = service_fn(move |_req: Request<hyper::body::Incoming>| {
                let metrics = metrics.clone();
                async move {
                    use prometheus::Encoder;
                    let encoder = prometheus::TextEncoder::new();
                    let metric_families = metrics.gather();
                    let mut buffer = Vec::new();
                    encoder.encode(&metric_families, &mut buffer).unwrap();

                    Ok::<_, anyhow::Error>(
                        Response::builder()
                            .status(200)
                            .header("content-type", "text/plain; version=0.0.4")
                            .body(http_body_util::Full::new(bytes::Bytes::from(buffer)))
                            .unwrap(),
                    )
                }
            });

            if let Err(err) = http1::Builder::new()
                .serve_connection(io, service)
                .await
            {
                error!("Metrics server error: {:?}", err);
            }
        });
    }
}
