use http::HeaderMap;
use crate::engine::RateLimitDecision;

pub const HEADER_LIMIT: &str = "X-RateLimit-Limit";
pub const HEADER_REMAINING: &str = "X-RateLimit-Remaining";
pub const HEADER_RESET: &str = "X-RateLimit-Reset";
pub const HEADER_RETRY_AFTER: &str = "Retry-After";

/// Injects standard rate-limiting headers into response header map
pub fn inject_rate_limit_headers(headers: &mut HeaderMap, decision: &RateLimitDecision) {
    if let Ok(val) = decision.limit.to_string().parse() {
        headers.insert(HEADER_LIMIT, val);
    }
    if let Ok(val) = decision.remaining.to_string().parse() {
        headers.insert(HEADER_REMAINING, val);
    }
    let reset_secs = decision.reset_after.as_secs().max(1);
    if let Ok(val) = reset_secs.to_string().parse() {
        headers.insert(HEADER_RESET, val);
    }
    if !decision.allowed {
        if let Ok(val) = reset_secs.to_string().parse() {
            headers.insert(HEADER_RETRY_AFTER, val);
        }
    }
}
