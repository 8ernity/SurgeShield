use async_trait::async_trait;
use dashmap::DashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::{debug, info};

use crate::engine::{
    EngineState, RateLimitDecision, RateLimiterAlgorithm, SlidingWindowEngine, SlidingWindowState,
    TokenBucketEngine, TokenBucketState,
};
use crate::error::Result;
use crate::store::RateLimitStore;

#[derive(Debug, Clone)]
struct Record {
    state: EngineState,
    last_accessed: Instant,
}

/// High-performance, thread-safe in-memory store backed by DashMap with background TTL eviction.
#[derive(Clone)]
pub struct MemoryStore {
    algorithm: RateLimiterAlgorithm,
    records: Arc<DashMap<String, Record>>,
}

impl MemoryStore {
    /// Create a new MemoryStore with Token Bucket algorithm and default 5-minute TTL eviction task
    pub fn new_token_bucket(capacity: u64, refill_rate_per_sec: f64) -> Self {
        let engine = TokenBucketEngine::new(capacity, refill_rate_per_sec);
        Self::with_algorithm(
            RateLimiterAlgorithm::TokenBucket(engine),
            Duration::from_secs(300),
        )
    }

    /// Create a new MemoryStore with Sliding Window algorithm and default 5-minute TTL eviction task
    pub fn new_sliding_window(max_requests: u64, window_duration: Duration) -> Self {
        let engine = SlidingWindowEngine::new(max_requests, window_duration);
        Self::with_algorithm(
            RateLimiterAlgorithm::SlidingWindow(engine),
            Duration::from_secs(300),
        )
    }

    /// Instantiate MemoryStore with specified algorithm and start background cleanup worker
    pub fn with_algorithm(algorithm: RateLimiterAlgorithm, record_ttl: Duration) -> Self {
        let records = Arc::new(DashMap::new());

        // Spawn background TTL eviction worker to prevent OOM leaks
        let records_clone = Arc::clone(&records);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(record_ttl / 2);
            loop {
                interval.tick().await;
                let now = Instant::now();
                let mut evicted = 0;
                records_clone.retain(|key: &String, record: &mut Record| {
                    if now.duration_since(record.last_accessed) > record_ttl {
                        evicted += 1;
                        debug!(key = %key, "Evicted stale rate limit record");
                        false
                    } else {
                        true
                    }
                });
                if evicted > 0 {
                    info!(
                        count = evicted,
                        "Completed rate limiter background TTL eviction pass"
                    );
                }
            }
        });

        Self { algorithm, records }
    }

    /// Get total active keys currently stored in memory
    pub fn active_keys_count(&self) -> usize {
        self.records.len()
    }
}

#[async_trait]
impl RateLimitStore for MemoryStore {
    async fn check_and_consume(&self, key: &str, cost: u64) -> Result<RateLimitDecision> {
        let now = Instant::now();
        let mut entry = self.records.entry(key.to_string()).or_insert_with(|| {
            let initial_state = match &self.algorithm {
                RateLimiterAlgorithm::TokenBucket(tb) => {
                    // Start bucket full
                    EngineState::TokenBucket(TokenBucketState::new(
                        tb.evaluate_state(&mut TokenBucketState::new(1), 0).limit,
                    ))
                }
                RateLimiterAlgorithm::SlidingWindow(_) => {
                    EngineState::SlidingWindow(SlidingWindowState::new())
                }
            };
            Record {
                state: initial_state,
                last_accessed: now,
            }
        });

        let record = entry.value_mut();
        record.last_accessed = now;

        let decision = match (&self.algorithm, &mut record.state) {
            (RateLimiterAlgorithm::TokenBucket(engine), EngineState::TokenBucket(state)) => {
                engine.evaluate_state(state, cost)
            }
            (RateLimiterAlgorithm::SlidingWindow(engine), EngineState::SlidingWindow(state)) => {
                engine.evaluate_state(state, cost)
            }
            _ => unreachable!("Engine and state algorithm mismatch"),
        };

        Ok(decision)
    }
}
