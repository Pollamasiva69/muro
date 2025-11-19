use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::{debug, warn};

use muro_common::{MuroError, ThreatScore};

/// Web Application Firewall Engine
pub struct WafEngine {
    rules: Vec<WafRule>,
    custom_rules: Vec<CustomRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WafRule {
    pub id: String,
    pub name: String,
    pub pattern: String,
    #[serde(skip)]
    pub compiled: Option<Regex>,
    pub severity: Severity,
    pub category: RuleCategory,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Low = 10,
    Medium = 30,
    High = 60,
    Critical = 90,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RuleCategory {
    SqlInjection,
    Xss,
    PathTraversal,
    CommandInjection,
    Csrf,
    HeaderInjection,
    Custom,
}

#[derive(Debug, Clone)]
pub struct CustomRule {
    pub name: String,
    pub pattern: Regex,
    pub severity: Severity,
}

impl WafEngine {
    pub fn new() -> Self {
        let mut waf = Self {
            rules: Vec::new(),
            custom_rules: Vec::new(),
        };
        waf.load_default_rules();
        waf
    }

    pub fn with_custom_rules(mut self, rules: Vec<CustomRule>) -> Self {
        self.custom_rules = rules;
        self
    }

    fn load_default_rules(&mut self) {
        // SQL Injection patterns
        self.add_rule(WafRule {
            id: "sqli-001".to_string(),
            name: "SQL Injection - UNION SELECT".to_string(),
            pattern: r"(?i)(union\s+select|union\s+all\s+select)".to_string(),
            compiled: None,
            severity: Severity::Critical,
            category: RuleCategory::SqlInjection,
            enabled: true,
        });

        self.add_rule(WafRule {
            id: "sqli-002".to_string(),
            name: "SQL Injection - OR 1=1".to_string(),
            pattern: r"(?i)(or\s+[0-9]+\s*=\s*[0-9]+|or\s+['\"][^'\"]*['\"]\\s*=\s*['\"])".to_string(),
            compiled: None,
            severity: Severity::Critical,
            category: RuleCategory::SqlInjection,
            enabled: true,
        });

        self.add_rule(WafRule {
            id: "sqli-003".to_string(),
            name: "SQL Injection - Comment Injection".to_string(),
            pattern: r"(?i)(--|#|/\*|\*/|;)".to_string(),
            compiled: None,
            severity: Severity::High,
            category: RuleCategory::SqlInjection,
            enabled: true,
        });

        self.add_rule(WafRule {
            id: "sqli-004".to_string(),
            name: "SQL Injection - EXEC/EXECUTE".to_string(),
            pattern: r"(?i)(exec\s*\(|execute\s*\(|exec\s+sp_|execute\s+sp_)".to_string(),
            compiled: None,
            severity: Severity::Critical,
            category: RuleCategory::SqlInjection,
            enabled: true,
        });

        // XSS patterns
        self.add_rule(WafRule {
            id: "xss-001".to_string(),
            name: "XSS - Script Tag".to_string(),
            pattern: r"(?i)<script[^>]*>.*?</script>".to_string(),
            compiled: None,
            severity: Severity::High,
            category: RuleCategory::Xss,
            enabled: true,
        });

        self.add_rule(WafRule {
            id: "xss-002".to_string(),
            name: "XSS - Event Handlers".to_string(),
            pattern: r"(?i)on(load|error|click|mouse|focus|blur|change|submit)\s*=".to_string(),
            compiled: None,
            severity: Severity::High,
            category: RuleCategory::Xss,
            enabled: true,
        });

        self.add_rule(WafRule {
            id: "xss-003".to_string(),
            name: "XSS - JavaScript Protocol".to_string(),
            pattern: r"(?i)javascript\s*:".to_string(),
            compiled: None,
            severity: Severity::High,
            category: RuleCategory::Xss,
            enabled: true,
        });

        self.add_rule(WafRule {
            id: "xss-004".to_string(),
            name: "XSS - Data URI".to_string(),
            pattern: r"(?i)data\s*:\s*text/html".to_string(),
            compiled: None,
            severity: Severity::Medium,
            category: RuleCategory::Xss,
            enabled: true,
        });

        // Path Traversal patterns
        self.add_rule(WafRule {
            id: "path-001".to_string(),
            name: "Path Traversal - Directory Traversal".to_string(),
            pattern: r"(\.\./|\.\.\\|%2e%2e/|%2e%2e\\)".to_string(),
            compiled: None,
            severity: Severity::High,
            category: RuleCategory::PathTraversal,
            enabled: true,
        });

        self.add_rule(WafRule {
            id: "path-002".to_string(),
            name: "Path Traversal - Absolute Path".to_string(),
            pattern: r"(?i)(^/etc/|^c:\\|/windows/|/system32/)".to_string(),
            compiled: None,
            severity: Severity::High,
            category: RuleCategory::PathTraversal,
            enabled: true,
        });

        // Command Injection patterns
        self.add_rule(WafRule {
            id: "cmdi-001".to_string(),
            name: "Command Injection - Shell Metacharacters".to_string(),
            pattern: r"[;&|`$\n\r]".to_string(),
            compiled: None,
            severity: Severity::Critical,
            category: RuleCategory::CommandInjection,
            enabled: true,
        });

        // Header Injection
        self.add_rule(WafRule {
            id: "header-001".to_string(),
            name: "Header Injection - CRLF".to_string(),
            pattern: r"(%0d%0a|\\r\\n|\\n|\\r)".to_string(),
            compiled: None,
            severity: Severity::High,
            category: RuleCategory::HeaderInjection,
            enabled: true,
        });

        // Compile all regex patterns
        for rule in &mut self.rules {
            if let Ok(re) = Regex::new(&rule.pattern) {
                rule.compiled = Some(re);
            } else {
                warn!("Failed to compile regex for rule {}: {}", rule.id, rule.pattern);
            }
        }
    }

    pub fn add_rule(&mut self, rule: WafRule) {
        self.rules.push(rule);
    }

    /// Analyze request and return threat score and matched rules
    pub fn analyze_request(
        &self,
        method: &str,
        path: &str,
        query: &str,
        headers: &HashMap<String, String>,
        body: Option<&str>,
    ) -> WafResult {
        let mut matched_rules = Vec::new();
        let mut total_score = 0u32;

        // Check path
        for rule in &self.rules {
            if !rule.enabled {
                continue;
            }

            if let Some(ref re) = rule.compiled {
                if re.is_match(path) {
                    debug!("WAF rule matched: {} on path", rule.id);
                    matched_rules.push(rule.id.clone());
                    total_score += rule.severity as u32;
                }
            }
        }

        // Check query string
        if !query.is_empty() {
            for rule in &self.rules {
                if !rule.enabled {
                    continue;
                }

                if let Some(ref re) = rule.compiled {
                    if re.is_match(query) {
                        debug!("WAF rule matched: {} on query", rule.id);
                        matched_rules.push(rule.id.clone());
                        total_score += rule.severity as u32;
                    }
                }
            }
        }

        // Check headers
        for (name, value) in headers {
            for rule in &self.rules {
                if !rule.enabled {
                    continue;
                }

                if let Some(ref re) = rule.compiled {
                    if re.is_match(value) {
                        debug!("WAF rule matched: {} on header {}", rule.id, name);
                        matched_rules.push(rule.id.clone());
                        total_score += rule.severity as u32;
                    }
                }
            }
        }

        // Check body if present
        if let Some(body_content) = body {
            for rule in &self.rules {
                if !rule.enabled {
                    continue;
                }

                if let Some(ref re) = rule.compiled {
                    if re.is_match(body_content) {
                        debug!("WAF rule matched: {} on body", rule.id);
                        matched_rules.push(rule.id.clone());
                        total_score += rule.severity as u32;
                    }
                }
            }
        }

        // Check custom rules
        for custom_rule in &self.custom_rules {
            let targets = [path, query, body.unwrap_or("")].concat();
            if custom_rule.pattern.is_match(&targets) {
                debug!("Custom WAF rule matched: {}", custom_rule.name);
                matched_rules.push(custom_rule.name.clone());
                total_score += custom_rule.severity as u32;
            }
        }

        // Calculate threat score (0-100)
        let threat_score = ThreatScore::new((total_score.min(100)) as u8);

        WafResult {
            threat_score,
            matched_rules,
            blocked: threat_score.is_high_risk(),
        }
    }

    /// Quick check if request should be blocked
    pub fn should_block(
        &self,
        method: &str,
        path: &str,
        query: &str,
        headers: &HashMap<String, String>,
        body: Option<&str>,
    ) -> bool {
        let result = self.analyze_request(method, path, query, headers, body);
        result.blocked
    }
}

#[derive(Debug, Clone)]
pub struct WafResult {
    pub threat_score: ThreatScore,
    pub matched_rules: Vec<String>,
    pub blocked: bool,
}

impl Default for WafEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Pre-compiled common attack patterns for performance
pub mod patterns {
    use super::*;

    pub static SQL_INJECTION: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(union|select|insert|update|delete|drop|create|alter|exec|execute|script|javascript|eval)").unwrap()
    });

    pub static XSS: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(<script|javascript:|onerror=|onload=|eval\(|expression\()").unwrap()
    });

    pub static PATH_TRAVERSAL: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(\.\./|\.\.\\|%2e%2e)").unwrap()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sql_injection_detection() {
        let waf = WafEngine::new();
        let headers = HashMap::new();

        let result = waf.analyze_request(
            "GET",
            "/api/users",
            "id=1 OR 1=1",
            &headers,
            None,
        );

        assert!(result.threat_score.value() > 0);
        assert!(!result.matched_rules.is_empty());
    }

    #[test]
    fn test_xss_detection() {
        let waf = WafEngine::new();
        let headers = HashMap::new();

        let result = waf.analyze_request(
            "GET",
            "/search",
            "q=<script>alert('xss')</script>",
            &headers,
            None,
        );

        assert!(result.threat_score.value() > 0);
        assert!(!result.matched_rules.is_empty());
    }

    #[test]
    fn test_path_traversal_detection() {
        let waf = WafEngine::new();
        let headers = HashMap::new();

        let result = waf.analyze_request(
            "GET",
            "/files/../../etc/passwd",
            "",
            &headers,
            None,
        );

        assert!(result.threat_score.value() > 0);
        assert!(!result.matched_rules.is_empty());
    }

    #[test]
    fn test_legitimate_request() {
        let waf = WafEngine::new();
        let headers = HashMap::new();

        let result = waf.analyze_request(
            "GET",
            "/api/users",
            "page=1&limit=10",
            &headers,
            None,
        );

        assert_eq!(result.threat_score.value(), 0);
        assert!(result.matched_rules.is_empty());
        assert!(!result.blocked);
    }
}
