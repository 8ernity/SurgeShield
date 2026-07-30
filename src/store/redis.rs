use std::time::Duration;
use async_trait::async_trait;
use redis::aio::MultiplexedConnection;
use redis::{AsyncCommands, Script};

use crate::engine::RateLimitDecision;
use crate::error::{RateLimiterError, Result};
use crate::store::RateLimitStore;

/// Atomic Redis Lua script for multi-node distributed Token Bucket rate limiting
const LUA_TOKEN_BUCKET: &str = r#"
local key = KEYS[1]
local capacity = tonumber(ARGV[1])
local refill_rate = tonumber(ARGV[2])
local cost = tonumber(ARGV[3])
local now = tonumber(ARGV[4])

local data = redis.call("HMGET", key, "tokens", "last_refill")
local tokens = tonumber(data[1])
local last_refill = tonumber(data[2])

if tokens == nil then
    tokens = capacity
    last_refill = now
else
    local elapsed = math.max(0, now - last_refill)
    tokens = math.min(capacity, tokens + elapsed * refill_rate)
end

local allowed = 0
local remaining = tokens
local reset_after = 0

if tokens >= cost then
    allowed = 1
    tokens = tokens - cost
    remaining = math.floor(tokens)
    last_refill = now
    redis.call("HMSET", key, "tokens", tokens, "last_refill", last_refill)
    local ttl = math.ceil(capacity / math.max(0.1, refill_rate))
    redis.call("EXPIRE", key, math.max(60, ttl))
else
    local needed = cost - tokens
    reset_after = math.ceil(needed / math.max(0.1, refill_rate))
end

return { allowed, math.floor(remaining), reset_after }
"#;

/// High-performance, distributed Redis store for cluster-wide rate limiting
#[derive(Clone)]
pub struct RedisStore {
    conn: MultiplexedConnection,
    capacity: u64,
    refill_rate_per_sec: f64,
    prefix: String,
    script: Script,
}

impl RedisStore {
    /// Create a new RedisStore connecting to the given Redis URL (e.g., "redis://127.0.0.1:6379/")
    pub async fn new(redis_url: &str, capacity: u64, refill_rate_per_sec: f64) -> Result<Self> {
        let client = redis::Client::open(redis_url)
            .map_err(|e| RateLimiterError::ConfigError(format!("Invalid Redis URL: {e}")))?;

        let conn = client
            .get_multiplexed_tokio_connection()
            .await
            .map_err(|e| RateLimiterError::Internal(format!("Failed to connect to Redis: {e}")))?;

        let script = Script::new(LUA_TOKEN_BUCKET);

        Ok(Self {
            conn,
            capacity,
            refill_rate_per_sec,
            prefix: "surgeshield:ratelimit:".to_string(),
            script,
        })
    }

    /// Customize the Redis key namespace prefix (default: "surgeshield:ratelimit:")
    pub fn with_prefix(mut self, prefix: &str) -> Self {
        self.prefix = prefix.to_string();
        self
    }
}

#[async_trait]
impl RateLimitStore for RedisStore {
    async fn check_and_consume(&self, key: &str, cost: u64) -> Result<RateLimitDecision> {
        let full_key = format!("{}{}", self.prefix, key);
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_secs_f64();

        let mut conn = self.conn.clone();
        let eval_result: (i64, u64, u64) = self
            .script
            .key(full_key)
            .arg(self.capacity)
            .arg(self.refill_rate_per_sec)
            .arg(cost)
            .arg(now_secs)
            .invoke_async(&mut conn)
            .await
            .map_err(|e| RateLimiterError::Internal(format!("Redis Lua evaluation error: {e}")))?;

        let (allowed_flag, remaining, reset_after_secs) = eval_result;
        let allowed = allowed_flag == 1;

        Ok(RateLimitDecision {
            allowed,
            limit: self.capacity,
            remaining,
            reset_after: Duration::from_secs(reset_after_secs),
        })
    }
}
