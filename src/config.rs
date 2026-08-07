use crate::error::{RateLimiterError, Result};
use http::Request;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tracing::info;

/// Deserializable SurgeShield Configuration from surgeshield.toml
#[derive(Debug, Clone, Deserialize)]
pub struct SurgeShieldConfig {
    #[serde(default)]
    pub rate_limiter: RateLimiterConfig,
    #[serde(default)]
    pub jail: JailConfigToml,
}

#[allow(clippy::derivable_impls)]
impl Default for SurgeShieldConfig {
    fn default() -> Self {
        Self {
            rate_limiter: RateLimiterConfig::default(),
            jail: JailConfigToml::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RateLimiterConfig {
    pub capacity: u64,
    pub refill_rate_per_sec: f64,
}

impl Default for RateLimiterConfig {
    fn default() -> Self {
        Self {
            capacity: 5,
            refill_rate_per_sec: 1.0,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct JailConfigToml {
    pub enabled: bool,
    pub max_violations: u32,
    pub ban_duration_secs: u64,
}

impl Default for JailConfigToml {
    fn default() -> Self {
        Self {
            enabled: true,
            max_violations: 5,
            ban_duration_secs: 60,
        }
    }
}

/// Thread-safe, atomically updateable handle for live configuration with zero-downtime hot-reloading
#[derive(Debug, Clone)]
pub struct ConfigHandle {
    inner: Arc<RwLock<SurgeShieldConfig>>,
    path: PathBuf,
}

impl ConfigHandle {
    /// Load configuration from a TOML file
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let p = path.as_ref().to_path_buf();
        let content = std::fs::read_to_string(&p).map_err(|e| {
            RateLimiterError::ConfigError(format!("Failed to read config file '{:?}': {e}", p))
        })?;

        let config: SurgeShieldConfig = toml::from_str(&content).map_err(|e| {
            RateLimiterError::ConfigError(format!("Failed to parse config file '{:?}': {e}", p))
        })?;

        info!("Loaded SurgeShield config from {:?}", p);

        Ok(Self {
            inner: Arc::new(RwLock::new(config)),
            path: p,
        })
    }

    /// Read current snapshot of configuration
    pub fn get(&self) -> SurgeShieldConfig {
        self.inner.read().unwrap().clone()
    }

    /// Start a background worker to watch file modifications and auto-reload on changes
    pub fn start_auto_reload(&self, poll_interval: Duration) {
        let handle = self.clone();
        tokio::spawn(async move {
            let mut last_modified = std::fs::metadata(&handle.path)
                .and_then(|m| m.modified())
                .ok();

            let mut timer = tokio::time::interval(poll_interval);
            loop {
                timer.tick().await;
                if let Ok(meta) = std::fs::metadata(&handle.path) {
                    if let Ok(modified) = meta.modified() {
                        if !last_modified.is_some_and(|lm| modified <= lm) {
                            last_modified = Some(modified);
                            if let Ok(content) = std::fs::read_to_string(&handle.path) {
                                if let Ok(new_cfg) = toml::from_str::<SurgeShieldConfig>(&content) {
                                    *handle.inner.write().unwrap() = new_cfg.clone();
                                    println!(
                                        "🔄 [SurgeShield Hot-Reload] Config reloaded live from {:?}! Capacity: {}, Refill: {}/s, Jail Max Violations: {}",
                                        handle.path,
                                        new_cfg.rate_limiter.capacity,
                                        new_cfg.rate_limiter.refill_rate_per_sec,
                                        new_cfg.jail.max_violations
                                    );
                                }
                            }
                        }
                    }
                }
            }
        });
    }
}

/// Strategy for extracting unique client identification key from incoming HTTP requests.
#[derive(Clone)]
pub enum KeyExtractor {
    /// Extract IP address from standard headers (X-Forwarded-For, X-Real-IP)
    ClientIp,
    /// Extract value of a specific HTTP Header (e.g., "Authorization", "X-API-Key")
    Header(String),
    /// Extract URI route path (e.g., "/api/login")
    RoutePath,
    /// Combine multiple extractors into a colon-separated composite key (e.g. "IP:Path")
    Composite(Vec<KeyExtractor>),
    /// Custom closure extractor function
    #[allow(clippy::type_complexity)]
    Custom(Arc<dyn Fn(&Request<()>) -> Option<String> + Send + Sync>),
}

impl std::fmt::Debug for KeyExtractor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ClientIp => write!(f, "KeyExtractor::ClientIp"),
            Self::Header(h) => write!(f, "KeyExtractor::Header({})", h),
            Self::RoutePath => write!(f, "KeyExtractor::RoutePath"),
            Self::Composite(v) => write!(f, "KeyExtractor::Composite({:?})", v),
            Self::Custom(_) => write!(f, "KeyExtractor::Custom(<closure>)"),
        }
    }
}

impl KeyExtractor {
    /// Extract rate limit key string from request
    pub fn extract<B>(&self, req: &Request<B>) -> Option<String> {
        match self {
            KeyExtractor::ClientIp => {
                // Check X-Forwarded-For header
                if let Some(forwarded) = req.headers().get("X-Forwarded-For") {
                    if let Ok(s) = forwarded.to_str() {
                        if let Some(first_ip) = s.split(',').next() {
                            return Some(first_ip.trim().to_string());
                        }
                    }
                }
                // Check X-Real-IP header
                if let Some(real_ip) = req.headers().get("X-Real-IP") {
                    if let Ok(s) = real_ip.to_str() {
                        return Some(s.trim().to_string());
                    }
                }
                // Fallback default
                Some("127.0.0.1".to_string())
            }
            KeyExtractor::Header(header_name) => req
                .headers()
                .get(header_name)
                .and_then(|val| val.to_str().ok())
                .map(|s| s.to_string()),
            KeyExtractor::RoutePath => Some(req.uri().path().to_string()),
            KeyExtractor::Composite(extractors) => {
                let parts: Vec<String> = extractors
                    .iter()
                    .filter_map(|ext| ext.extract(req))
                    .collect();
                if parts.is_empty() {
                    None
                } else {
                    Some(parts.join(":"))
                }
            }
            KeyExtractor::Custom(func) => {
                // Construct unit body request reference for inspection
                let (parts, _) = req.struct_ref();
                let dummy_req = Request::from_parts(parts, ());
                func(&dummy_req)
            }
        }
    }
}

trait StructRef {
    fn struct_ref(&self) -> (http::request::Parts, ());
}

impl<B> StructRef for Request<B> {
    fn struct_ref(&self) -> (http::request::Parts, ()) {
        let (parts, _) = Request::new(()).into_parts();
        let mut clone_parts = parts;
        clone_parts.method = self.method().clone();
        clone_parts.uri = self.uri().clone();
        clone_parts.version = self.version();
        clone_parts.headers = self.headers().clone();
        (clone_parts, ())
    }
}
