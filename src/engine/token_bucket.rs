use std::time::{Duration, Instant};
use crate::engine::RateLimitDecision;

/// Configuration parameters for Token Bucket Algorithm.
#[derive(Debug, Clone, Copy)]
pub struct TokenBucketConfig {
    /// Maximum bucket capacity (burst limit)
    pub capacity: u64,
    /// Refill rate in tokens per second
    pub refill_rate_per_sec: f64,
}

/// Dynamic state stored per key for Token Bucket.
#[derive(Debug, Clone)]
pub struct TokenBucketState {
    /// Current floating point token balance
    pub tokens: f64,
    /// Timestamp of last token replenishment calculation
    pub last_refill: Instant,
}

impl TokenBucketState {
    /// Create new state with bucket full of tokens
    pub fn new(capacity: u64) -> Self {
        Self {
            tokens: capacity as f64,
            last_refill: Instant::now(),
        }
    }
}

/// Token Bucket Engine
#[derive(Debug, Clone)]
pub struct TokenBucketEngine {
    config: TokenBucketConfig,
}

impl TokenBucketEngine {
    /// Instantiate a new TokenBucketEngine
    pub fn new(capacity: u64, refill_rate_per_sec: f64) -> Self {
        Self {
            config: TokenBucketConfig {
                capacity,
                refill_rate_per_sec,
            },
        }
    }

    /// Evaluates if request cost can be fulfilled
    pub fn evaluate_state(&self, state: &mut TokenBucketState, cost: u64) -> RateLimitDecision {
        let now = Instant::now();
        let elapsed = now.duration_since(state.last_refill).as_secs_f64();

        // Replenish tokens based on elapsed time
        let max_cap = self.config.capacity as f64;
        let refilled = state.tokens + elapsed * self.config.refill_rate_per_sec;
        state.tokens = refilled.min(max_cap);
        state.last_refill = now;

        if state.tokens >= cost as f64 {
            state.tokens -= cost as f64;
            let remaining = state.tokens.floor() as u64;
            RateLimitDecision {
                allowed: true,
                limit: self.config.capacity,
                remaining,
                reset_after: Duration::ZERO,
            }
        } else {
            let needed = cost as f64 - state.tokens;
            let secs_needed = if self.config.refill_rate_per_sec > 0.0 {
                needed / self.config.refill_rate_per_sec
            } else {
                3600.0
            };

            RateLimitDecision {
                allowed: false,
                limit: self.config.capacity,
                remaining: state.tokens.floor() as u64,
                reset_after: Duration::from_secs_f64(secs_needed.max(0.1)),
            }
        }
    }
}
