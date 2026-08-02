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

pub mod error;
pub mod engine;
pub mod store;
pub mod config;
pub mod middleware;
pub mod metrics;
pub mod dashboard;
pub mod jail;

pub use error::{RateLimiterError, Result};
pub use engine::{
    RateLimitDecision, EngineState, RateLimiterAlgorithm,
    TokenBucketEngine, TokenBucketState, SlidingWindowEngine, SlidingWindowState,
};
pub use store::{RateLimitStore, MemoryStore, RedisStore};
pub use config::{KeyExtractor, SurgeShieldConfig, RateLimiterConfig, JailConfigToml, ConfigHandle};
pub use middleware::{RateLimiterLayer, RateLimiterService};
pub use metrics::init_prometheus;
pub use dashboard::render_dashboard;
pub use jail::{JailConfig, JailManager};


