pub mod memory;
pub mod redis;

pub use memory::MemoryStore;
pub use redis::RedisStore;

use crate::engine::RateLimitDecision;
use crate::error::Result;
use async_trait::async_trait;

/// Abstract trait for thread-safe rate limit storage backends.
#[async_trait]
pub trait RateLimitStore: Send + Sync + 'static {
    /// Evaluates key against rate limiter algorithm and consumes cost if allowed.
    async fn check_and_consume(&self, key: &str, cost: u64) -> Result<RateLimitDecision>;
}
