pub mod token_bucket;
pub mod sliding_window;

use std::time::Duration;
pub use token_bucket::{TokenBucketEngine, TokenBucketState};
pub use sliding_window::{SlidingWindowEngine, SlidingWindowState};

/// Decision outcome returned by rate limiter engines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitDecision {
    /// Whether the request is permitted
    pub allowed: bool,
    /// Maximum capacity/limit allowed in configured window
    pub limit: u64,
    /// Remaining request tokens/slots available
    pub remaining: u64,
    /// Duration after which the rate limit quota resets or recovers
    pub reset_after: Duration,
}

/// Enum wrapper for algorithms supported by the rate limiter.
#[derive(Debug, Clone)]
pub enum RateLimiterAlgorithm {
    /// Token Bucket algorithm with burst capacity & continuous refill rate
    TokenBucket(TokenBucketEngine),
    /// Sliding Window Counter algorithm with smooth window boundaries
    SlidingWindow(SlidingWindowEngine),
}

/// Dynamic state stored per key in memory.
#[derive(Debug, Clone)]
pub enum EngineState {
    /// State for Token Bucket
    TokenBucket(TokenBucketState),
    /// State for Sliding Window
    SlidingWindow(SlidingWindowState),
}
