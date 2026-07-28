//! # Rust Rate Limiter
//!
//! A high-performance, asynchronous, thread-safe rate limiter library and Tower/Axum middleware in Rust.
//!
//! ## Quick Example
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

pub use error::{RateLimiterError, Result};
pub use engine::{
    RateLimitDecision, EngineState, RateLimiterAlgorithm,
    TokenBucketEngine, TokenBucketState, SlidingWindowEngine, SlidingWindowState,
};
pub use store::{RateLimitStore, MemoryStore};
pub use config::KeyExtractor;
pub use middleware::{RateLimiterLayer, RateLimiterService};
