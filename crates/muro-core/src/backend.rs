use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::time::interval;
use tracing::{debug, error, info, warn};

use crate::config::BackendConfig;

#[derive(Debug, Clone)]
pub struct Backend {
    pub name: String,
    pub address: String,
    pub port: u16,
    pub weight: u32,
    pub healthy: Arc<AtomicBool>,
    pub active_connections: Arc<AtomicUsize>,
    pub max_connections: usize,
}

impl Backend {
    pub fn new(config: &BackendConfig) -> Self {
        Self {
            name: config.name.clone(),
            address: config.address.clone(),
            port: config.port,
            weight: config.weight,
            healthy: Arc::new(AtomicBool::new(true)),
            active_connections: Arc::new(AtomicUsize::new(0)),
            max_connections: config.max_connections,
        }
    }

    pub fn is_healthy(&self) -> bool {
        self.healthy.load(Ordering::Relaxed)
    }

    pub fn set_healthy(&self, healthy: bool) {
        self.healthy.store(healthy, Ordering::Relaxed);
    }

    pub fn get_active_connections(&self) -> usize {
        self.active_connections.load(Ordering::Relaxed)
    }

    pub fn can_accept_connection(&self) -> bool {
        self.is_healthy() && self.get_active_connections() < self.max_connections
    }

    pub fn acquire_connection(&self) -> bool {
        if self.can_accept_connection() {
            self.active_connections.fetch_add(1, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    pub fn release_connection(&self) {
        self.active_connections.fetch_sub(1, Ordering::Relaxed);
    }
}

pub struct BackendPool {
    backends: Vec<Arc<Backend>>,
    current: AtomicUsize,
}

impl BackendPool {
    pub fn new(configs: &[BackendConfig]) -> Self {
        let backends = configs
            .iter()
            .map(|config| Arc::new(Backend::new(config)))
            .collect();

        Self {
            backends,
            current: AtomicUsize::new(0),
        }
    }

    /// Get next backend using Round-Robin
    pub fn get_backend(&self) -> Option<Arc<Backend>> {
        let mut attempts = 0;
        let total = self.backends.len();

        while attempts < total {
            let idx = self.current.fetch_add(1, Ordering::Relaxed) % total;
            let backend = &self.backends[idx];

            if backend.can_accept_connection() {
                debug!("Selected backend: {} (active: {})",
                    backend.name, backend.get_active_connections());
                return Some(Arc::clone(backend));
            }

            attempts += 1;
        }

        warn!("No available backends found");
        None
    }

    /// Get backend with least connections
    pub fn get_backend_least_conn(&self) -> Option<Arc<Backend>> {
        self.backends
            .iter()
            .filter(|b| b.can_accept_connection())
            .min_by_key(|b| b.get_active_connections())
            .map(Arc::clone)
    }

    /// Get backend by IP hash (consistent hashing)
    pub fn get_backend_ip_hash(&self, client_ip: &str) -> Option<Arc<Backend>> {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        client_ip.hash(&mut hasher);
        let hash = hasher.finish() as usize;

        let healthy: Vec<_> = self.backends
            .iter()
            .filter(|b| b.can_accept_connection())
            .collect();

        if healthy.is_empty() {
            return None;
        }

        let idx = hash % healthy.len();
        Some(Arc::clone(healthy[idx]))
    }

    pub fn get_all_backends(&self) -> &[Arc<Backend>] {
        &self.backends
    }

    /// Start health check task
    pub fn start_health_checks(&self, configs: Vec<BackendConfig>) {
        for (backend, config) in self.backends.iter().zip(configs.iter()) {
            let backend = Arc::clone(backend);
            let config = config.clone();

            tokio::spawn(async move {
                health_check_loop(backend, config).await;
            });
        }
    }
}

async fn health_check_loop(backend: Arc<Backend>, config: BackendConfig) {
    let mut interval = interval(Duration::from_secs(config.health_check_interval));

    loop {
        interval.tick().await;

        let url = format!("http://{}:{}{}",
            config.address,
            config.port,
            config.health_check_path
        );

        match perform_health_check(&url, config.health_check_timeout).await {
            Ok(true) => {
                if !backend.is_healthy() {
                    info!("Backend {} is now healthy", backend.name);
                    backend.set_healthy(true);
                }
            }
            Ok(false) | Err(_) => {
                if backend.is_healthy() {
                    warn!("Backend {} is now unhealthy", backend.name);
                    backend.set_healthy(false);
                }
            }
        }
    }
}

async fn perform_health_check(url: &str, timeout_secs: u64) -> anyhow::Result<bool> {
    let client = hyper::Client::builder(hyper_util::rt::TokioExecutor::new()).build_http();

    let req = hyper::Request::builder()
        .uri(url)
        .body(http_body_util::Empty::<bytes::Bytes>::new())?;

    match tokio::time::timeout(
        Duration::from_secs(timeout_secs),
        client.request(req),
    ).await {
        Ok(Ok(response)) => Ok(response.status().is_success()),
        _ => Ok(false),
    }
}
