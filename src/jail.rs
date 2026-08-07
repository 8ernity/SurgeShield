use dashmap::DashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Configuration options for dynamic IP blacklisting and jail policy
#[derive(Debug, Clone)]
pub struct JailConfig {
    /// Number of consecutive 429 rate-limit violations required to trigger a jail ban (default: 5)
    pub max_violations: u32,
    /// Duration of the temporary jail ban (default: 60 seconds)
    pub ban_duration: Duration,
}

impl Default for JailConfig {
    fn default() -> Self {
        Self {
            max_violations: 5,
            ban_duration: Duration::from_secs(60),
        }
    }
}

#[derive(Debug, Clone)]
struct ViolationState {
    consecutive_violations: u32,
    jailed_until: Option<Instant>,
}

/// Thread-safe, lock-free manager for dynamic IP blacklisting and jail tracking
#[derive(Debug, Clone)]
pub struct JailManager {
    inner: Arc<JailManagerInner>,
}

#[derive(Debug)]
struct JailManagerInner {
    config: JailConfig,
    states: DashMap<String, ViolationState>,
}

impl JailManager {
    /// Create a new JailManager with specified configuration policy
    pub fn new(config: JailConfig) -> Self {
        Self {
            inner: Arc::new(JailManagerInner {
                config,
                states: DashMap::new(),
            }),
        }
    }

    /// Create a default JailManager (5 violations -> 60s ban)
    pub fn default_manager() -> Self {
        Self::new(JailConfig::default())
    }

    /// Check if a client key is currently jailed. Returns remaining ban duration if jailed.
    pub fn is_jailed(&self, key: &str) -> Option<Duration> {
        let now = Instant::now();
        if let Some(state) = self.inner.states.get(key) {
            if let Some(until) = state.jailed_until {
                if now < until {
                    return Some(until - now);
                }
            }
        }
        None
    }

    /// Reset consecutive violations counter on a successful (allowed) request
    pub fn record_success(&self, key: &str) {
        if let Some(mut state) = self.inner.states.get_mut(key) {
            // Only reset violations if not currently jailed
            let is_jailed = state
                .jailed_until
                .is_some_and(|until| Instant::now() < until);
            if !is_jailed {
                state.consecutive_violations = 0;
            }
        }
    }

    /// Record a 429 rate limit violation for a key.
    /// Returns `(is_newly_jailed, remaining_ban_duration)`.
    pub fn record_violation(&self, key: &str) -> (bool, Option<Duration>) {
        let now = Instant::now();
        let mut state = self
            .inner
            .states
            .entry(key.to_string())
            .or_insert(ViolationState {
                consecutive_violations: 0,
                jailed_until: None,
            });

        // Check if already jailed
        if let Some(until) = state.jailed_until {
            if now < until {
                return (false, Some(until - now));
            }
            // Ban expired, reset state
            state.consecutive_violations = 0;
            state.jailed_until = None;
        }

        state.consecutive_violations += 1;

        if state.consecutive_violations >= self.inner.config.max_violations {
            let ban_duration = self.inner.config.ban_duration;
            state.jailed_until = Some(now + ban_duration);
            tracing::warn!(
                target: "surgeshield::jail",
                key = %key,
                consecutive_violations = state.consecutive_violations,
                ban_secs = ban_duration.as_secs(),
                "🚫 Client key placed in Jail due to repeated rate-limit violations!"
            );
            (true, Some(ban_duration))
        } else {
            (false, None)
        }
    }

    /// Get current total number of active jailed keys
    pub fn jailed_count(&self) -> usize {
        let now = Instant::now();
        self.inner
            .states
            .iter()
            .filter(|r| r.value().jailed_until.is_some_and(|until| now < until))
            .count()
    }
}
