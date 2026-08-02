use metrics::{counter, gauge, histogram};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use crate::error::{RateLimiterError, Result};

/// Initialize Prometheus metrics exporter and return rendering handle
pub fn init_prometheus() -> Result<PrometheusHandle> {
    let builder = PrometheusBuilder::new();
    builder
        .install_recorder()
        .map_err(|e| RateLimiterError::Internal(format!("Failed to install Prometheus recorder: {e}")))
}

/// Increment counter for allowed requests
pub fn record_allowed(key: &str) {
    counter!("surgeshield_requests_allowed_total", "key_id" => key.to_string()).increment(1);
}

/// Increment counter for blocked 429 requests
pub fn record_blocked(key: &str) {
    counter!("surgeshield_requests_blocked_total", "key_id" => key.to_string()).increment(1);
}

/// Increment counter for jailed 403 requests
pub fn record_jailed(key: &str) {
    counter!("surgeshield_requests_jailed_total", "key_id" => key.to_string()).increment(1);
}


/// Record rate limit evaluation latency in seconds
pub fn record_duration(secs: f64) {
    histogram!("surgeshield_evaluation_duration_seconds").record(secs);
}

/// Update active client keys gauge
pub fn record_active_keys(count: usize) {
    gauge!("surgeshield_active_keys").set(count as f64);
}
