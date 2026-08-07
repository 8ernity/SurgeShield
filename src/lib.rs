//! # SurgeShield Rate Limiter (`rust_rate_limiter`)
//!
//! A high-performance, asynchronous, lock-free rate limiter library, Prometheus metrics exporter, Redis distributed store, and Tower/Axum middleware in Rust.
//!
//! ## Quick Example (In-Memory)
//! ```rust,no_run
//! use rust_rate_limiter::{MemoryStore, RateLimiterLayer, KeyExtractor};
//! use std::time::Duration;
//!
//! // Token Bucket: 10 capacity, refills 2 per second
//! let store = MemoryStore::new_token_bucket(10, 2.0);
//! let middleware = RateLimiterLayer::new(store, KeyExtractor::ClientIp);
//! ```

pub mod config;
pub mod dashboard;
pub mod engine;
pub mod error;
pub mod jail;
pub mod metrics;
pub mod middleware;
pub mod store;

pub use config::{
    ConfigHandle, JailConfigToml, KeyExtractor, RateLimiterConfig, SurgeShieldConfig,
};
pub use dashboard::render_dashboard;
pub use engine::{
    EngineState, RateLimitDecision, RateLimiterAlgorithm, SlidingWindowEngine, SlidingWindowState,
    TokenBucketEngine, TokenBucketState,
};
pub use error::{RateLimiterError, Result};
pub use jail::{JailConfig, JailManager};
pub use metrics::init_prometheus;
pub use middleware::{RateLimiterLayer, RateLimiterService};
pub use store::{MemoryStore, RateLimitStore, RedisStore};
