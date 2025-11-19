use std::collections::HashMap;
use std::sync::Arc;

use dashmap::DashMap;
use ndarray::{Array1, Array2};
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use muro_common::ThreatScore;

/// ML-based traffic classifier for bot detection
pub struct TrafficClassifier {
    model: Option<ClassificationModel>,
    feature_cache: Arc<DashMap<String, CachedFeatures>>,
    fingerprint_db: Arc<DashMap<String, BotSignature>>,
}

#[derive(Debug, Clone)]
struct ClassificationModel {
    // Placeholder for actual ML model
    // In production, this would be a trained model (e.g., Random Forest, Neural Network)
    threshold: f64,
}

#[derive(Debug, Clone)]
struct CachedFeatures {
    features: Vec<f64>,
    timestamp: std::time::Instant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotSignature {
    pub name: String,
    pub category: BotCategory,
    pub threat_level: u8,
    pub patterns: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotCategory {
    SearchEngine,      // GoogleBot, BingBot
    GoodBot,          // Monitoring, uptime checkers
    Scraper,          // Content scrapers
    Malicious,        // Attack tools, DDoS bots
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestFeatures {
    // Behavioral features
    pub request_rate: f64,
    pub unique_paths_ratio: f64,
    pub avg_session_duration: f64,
    pub requests_per_session: f64,

    // HTTP features
    pub has_user_agent: bool,
    pub has_referer: bool,
    pub has_cookie: bool,
    pub header_count: usize,
    pub header_order_entropy: f64,

    // Content features
    pub avg_payload_size: f64,
    pub path_depth: usize,
    pub query_params_count: usize,

    // Timing features
    pub request_interval_variance: f64,
    pub time_of_day_pattern: f64,
}

impl RequestFeatures {
    pub fn to_vector(&self) -> Vec<f64> {
        vec![
            self.request_rate,
            self.unique_paths_ratio,
            self.avg_session_duration,
            self.requests_per_session,
            if self.has_user_agent { 1.0 } else { 0.0 },
            if self.has_referer { 1.0 } else { 0.0 },
            if self.has_cookie { 1.0 } else { 0.0 },
            self.header_count as f64,
            self.header_order_entropy,
            self.avg_payload_size,
            self.path_depth as f64,
            self.query_params_count as f64,
            self.request_interval_variance,
            self.time_of_day_pattern,
        ]
    }
}

impl TrafficClassifier {
    pub fn new() -> Self {
        let mut classifier = Self {
            model: Some(ClassificationModel { threshold: 0.7 }),
            feature_cache: Arc::new(DashMap::new()),
            fingerprint_db: Arc::new(DashMap::new()),
        };

        classifier.load_known_bots();
        classifier
    }

    fn load_known_bots(&mut self) {
        // Load known bot signatures
        let known_bots = vec![
            BotSignature {
                name: "Googlebot".to_string(),
                category: BotCategory::SearchEngine,
                threat_level: 0,
                patterns: vec!["googlebot".to_string(), "google.com/bot".to_string()],
            },
            BotSignature {
                name: "Bingbot".to_string(),
                category: BotCategory::SearchEngine,
                threat_level: 0,
                patterns: vec!["bingbot".to_string(), "bing.com/bingbot".to_string()],
            },
            BotSignature {
                name: "Scrapy".to_string(),
                category: BotCategory::Scraper,
                threat_level: 50,
                patterns: vec!["scrapy".to_string(), "python-requests".to_string()],
            },
            BotSignature {
                name: "curl".to_string(),
                category: BotCategory::Unknown,
                threat_level: 30,
                patterns: vec!["curl/".to_string()],
            },
            BotSignature {
                name: "wget".to_string(),
                category: BotCategory::Unknown,
                threat_level: 30,
                patterns: vec!["wget".to_string()],
            },
        ];

        for bot in known_bots {
            self.fingerprint_db.insert(bot.name.clone(), bot);
        }
    }

    /// Classify traffic based on user agent and behavior
    pub fn classify_request(
        &self,
        user_agent: Option<&str>,
        features: &RequestFeatures,
    ) -> ClassificationResult {
        // First, check against known bot signatures
        if let Some(ua) = user_agent {
            for entry in self.fingerprint_db.iter() {
                let bot = entry.value();
                if bot.patterns.iter().any(|pattern| ua.to_lowercase().contains(&pattern.to_lowercase())) {
                    return ClassificationResult {
                        is_bot: true,
                        bot_category: Some(bot.category),
                        confidence: 0.95,
                        threat_score: ThreatScore::new(bot.threat_level),
                    };
                }
            }
        }

        // Use ML model for unknown patterns
        let threat_score = self.calculate_threat_score(features);
        let is_bot = self.is_likely_bot(features);

        ClassificationResult {
            is_bot,
            bot_category: if is_bot { Some(BotCategory::Unknown) } else { None },
            confidence: 0.6,
            threat_score,
        }
    }

    fn is_likely_bot(&self, features: &RequestFeatures) -> bool {
        // Heuristic-based bot detection
        let bot_indicators = [
            !features.has_cookie,
            features.request_interval_variance < 0.1, // Very consistent timing
            features.request_rate > 10.0,             // High request rate
            features.unique_paths_ratio > 0.8,        // Visiting many unique paths
            features.header_count < 5,                // Minimal headers
        ];

        let bot_score = bot_indicators.iter().filter(|&&x| x).count();
        bot_score >= 3 // At least 3 indicators
    }

    fn calculate_threat_score(&self, features: &RequestFeatures) -> ThreatScore {
        let mut score = 0u8;

        // High request rate
        if features.request_rate > 50.0 {
            score += 30;
        } else if features.request_rate > 20.0 {
            score += 15;
        }

        // No user agent
        if !features.has_user_agent {
            score += 20;
        }

        // No cookies
        if !features.has_cookie {
            score += 10;
        }

        // Suspicious patterns
        if features.request_interval_variance < 0.05 {
            score += 15; // Too consistent (likely bot)
        }

        // High unique paths ratio (scanning behavior)
        if features.unique_paths_ratio > 0.9 {
            score += 25;
        }

        ThreatScore::new(score)
    }

    /// Analyze TLS fingerprint (JA3)
    pub fn analyze_tls_fingerprint(&self, ja3_hash: &str) -> TlsAnalysis {
        // JA3 is a method for creating SSL/TLS client fingerprints
        // In production, this would check against a database of known fingerprints

        // Known malicious JA3 hashes (example)
        let malicious_ja3 = [
            "5bd8836540d87a5fc7e641c2252e8e71", // Example malicious hash
        ];

        let is_malicious = malicious_ja3.contains(&ja3_hash);

        TlsAnalysis {
            ja3_hash: ja3_hash.to_string(),
            is_known_malicious: is_malicious,
            threat_score: if is_malicious {
                ThreatScore::new(90)
            } else {
                ThreatScore::new(0)
            },
        }
    }

    /// Browser fingerprinting analysis
    pub fn analyze_browser_fingerprint(
        &self,
        user_agent: &str,
        accept_headers: &[String],
        accept_language: Option<&str>,
        accept_encoding: Option<&str>,
    ) -> BrowserAnalysis {
        // Calculate fingerprint hash
        let fingerprint = format!(
            "{}|{}|{}|{}",
            user_agent,
            accept_headers.join(","),
            accept_language.unwrap_or(""),
            accept_encoding.unwrap_or("")
        );

        let fingerprint_hash = format!("{:x}", ahash::RandomState::with_seeds(1, 2, 3, 4).hash_one(&fingerprint));

        // Check for suspicious patterns
        let is_suspicious = user_agent.is_empty()
            || accept_headers.is_empty()
            || !user_agent.contains("Mozilla"); // Most browsers have Mozilla in UA

        BrowserAnalysis {
            fingerprint_hash,
            is_likely_browser: !is_suspicious,
            threat_score: if is_suspicious {
                ThreatScore::new(40)
            } else {
                ThreatScore::new(0)
            },
        }
    }

    /// Add custom bot signature
    pub fn add_bot_signature(&self, signature: BotSignature) {
        self.fingerprint_db.insert(signature.name.clone(), signature);
    }
}

#[derive(Debug, Clone)]
pub struct ClassificationResult {
    pub is_bot: bool,
    pub bot_category: Option<BotCategory>,
    pub confidence: f64,
    pub threat_score: ThreatScore,
}

#[derive(Debug, Clone)]
pub struct TlsAnalysis {
    pub ja3_hash: String,
    pub is_known_malicious: bool,
    pub threat_score: ThreatScore,
}

#[derive(Debug, Clone)]
pub struct BrowserAnalysis {
    pub fingerprint_hash: String,
    pub is_likely_browser: bool,
    pub threat_score: ThreatScore,
}

impl Default for TrafficClassifier {
    fn default() -> Self {
        Self::new()
    }
}

/// Behavioral analysis for anomaly detection
pub struct BehaviorAnalyzer {
    baseline_profiles: Arc<DashMap<String, BehaviorProfile>>,
}

#[derive(Debug, Clone)]
pub struct BehaviorProfile {
    pub avg_request_rate: f64,
    pub avg_session_duration: f64,
    pub common_paths: Vec<String>,
    pub typical_hours: Vec<u8>,
}

impl BehaviorAnalyzer {
    pub fn new() -> Self {
        Self {
            baseline_profiles: Arc::new(DashMap::new()),
        }
    }

    /// Detect anomalies based on historical behavior
    pub fn detect_anomaly(&self, client_id: &str, current_behavior: &RequestFeatures) -> AnomalyScore {
        if let Some(profile) = self.baseline_profiles.get(client_id) {
            let mut anomaly_score = 0.0;

            // Check request rate deviation
            let rate_deviation = (current_behavior.request_rate - profile.avg_request_rate).abs()
                / profile.avg_request_rate;
            if rate_deviation > 2.0 {
                anomaly_score += 30.0;
            }

            // Check session duration deviation
            let duration_deviation = (current_behavior.avg_session_duration - profile.avg_session_duration).abs()
                / profile.avg_session_duration.max(1.0);
            if duration_deviation > 3.0 {
                anomaly_score += 20.0;
            }

            AnomalyScore {
                score: anomaly_score.min(100.0),
                is_anomalous: anomaly_score > 50.0,
            }
        } else {
            // No baseline yet
            AnomalyScore {
                score: 0.0,
                is_anomalous: false,
            }
        }
    }

    /// Update behavior profile for a client
    pub fn update_profile(&self, client_id: &str, features: &RequestFeatures) {
        // Simplified profile update (in production, use exponential moving average)
        let profile = BehaviorProfile {
            avg_request_rate: features.request_rate,
            avg_session_duration: features.avg_session_duration,
            common_paths: Vec::new(),
            typical_hours: Vec::new(),
        };

        self.baseline_profiles.insert(client_id.to_string(), profile);
    }
}

impl Default for BehaviorAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct AnomalyScore {
    pub score: f64,
    pub is_anomalous: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bot_detection() {
        let classifier = TrafficClassifier::new();

        let features = RequestFeatures {
            request_rate: 100.0,
            unique_paths_ratio: 0.95,
            avg_session_duration: 1.0,
            requests_per_session: 50.0,
            has_user_agent: false,
            has_referer: false,
            has_cookie: false,
            header_count: 3,
            header_order_entropy: 0.5,
            avg_payload_size: 1024.0,
            path_depth: 3,
            query_params_count: 0,
            request_interval_variance: 0.01,
            time_of_day_pattern: 0.5,
        };

        let result = classifier.classify_request(None, &features);
        assert!(result.is_bot);
        assert!(result.threat_score.value() > 50);
    }

    #[test]
    fn test_googlebot_detection() {
        let classifier = TrafficClassifier::new();

        let features = RequestFeatures {
            request_rate: 5.0,
            unique_paths_ratio: 0.5,
            avg_session_duration: 10.0,
            requests_per_session: 10.0,
            has_user_agent: true,
            has_referer: true,
            has_cookie: false,
            header_count: 8,
            header_order_entropy: 2.0,
            avg_payload_size: 2048.0,
            path_depth: 2,
            query_params_count: 1,
            request_interval_variance: 0.3,
            time_of_day_pattern: 0.7,
        };

        let result = classifier.classify_request(
            Some("Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)"),
            &features
        );

        assert!(result.is_bot);
        assert_eq!(result.bot_category, Some(BotCategory::SearchEngine));
        assert_eq!(result.threat_score.value(), 0);
    }
}
