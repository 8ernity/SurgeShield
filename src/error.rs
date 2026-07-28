use thiserror::Error;

/// Custom error types for the rate limiter library.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum RateLimiterError {
    /// Request rate limit exceeded
    #[error("Rate limit exceeded for key '{key}'. Retry after {retry_after_secs}s.")]
    RateLimitExceeded {
        /// Identifier key that exceeded limit
        key: String,
        /// Seconds to wait before retrying
        retry_after_secs: u64,
    },

    /// Invalid configuration provided
    #[error("Configuration error: {0}")]
    ConfigError(String),

    /// Missing identification key in request
    #[error("Missing key for rate limiting: {0}")]
    MissingKey(String),

    /// Internal error
    #[error("Internal rate limiter error: {0}")]
    Internal(String),
}

/// Convenience result alias for RateLimiter operations.
pub type Result<T> = std::result::Result<T, RateLimiterError>;
