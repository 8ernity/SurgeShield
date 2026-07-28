use std::time::{Duration, Instant};
use crate::engine::RateLimitDecision;

/// Configuration parameters for Sliding Window Counter.
#[derive(Debug, Clone, Copy)]
pub struct SlidingWindowConfig {
    /// Maximum allowed requests per window
    pub max_requests: u64,
    /// Duration of each window (e.g. 60 seconds)
    pub window_duration: Duration,
}

/// Dynamic state stored per key for Sliding Window.
#[derive(Debug, Clone)]
pub struct SlidingWindowState {
    /// Count in previous window frame
    pub prev_count: u64,
    /// Count in current window frame
    pub curr_count: u64,
    /// Start timestamp of current window frame
    pub window_start: Instant,
}

impl SlidingWindowState {
    /// Create new empty sliding window state
    pub fn new() -> Self {
        Self {
            prev_count: 0,
            curr_count: 0,
            window_start: Instant::now(),
        }
    }
}

impl Default for SlidingWindowState {
    fn default() -> Self {
        Self::new()
    }
}

/// Sliding Window Engine
#[derive(Debug, Clone)]
pub struct SlidingWindowEngine {
    config: SlidingWindowConfig,
}

impl SlidingWindowEngine {
    /// Create a new SlidingWindowEngine
    pub fn new(max_requests: u64, window_duration: Duration) -> Self {
        Self {
            config: SlidingWindowConfig {
                max_requests,
                window_duration,
            },
        }
    }

    /// Evaluates if request cost can be fulfilled under sliding window rules
    pub fn evaluate_state(&self, state: &mut SlidingWindowState, cost: u64) -> RateLimitDecision {
        let now = Instant::now();
        let elapsed = now.duration_since(state.window_start);

        // Check if window frame has advanced
        if elapsed >= self.config.window_duration * 2 {
            // Expired past 2 full windows
            state.prev_count = 0;
            state.curr_count = 0;
            state.window_start = now;
        } else if elapsed >= self.config.window_duration {
            // Shift current to previous window
            state.prev_count = state.curr_count;
            state.curr_count = 0;
            state.window_start += self.config.window_duration;
        }

        let curr_elapsed = now.duration_since(state.window_start).as_secs_f64();
        let window_secs = self.config.window_duration.as_secs_f64();
        let weight = (window_secs - curr_elapsed).max(0.0) / window_secs;

        let estimated_count = (state.prev_count as f64 * weight) + state.curr_count as f64;
        let limit = self.config.max_requests;

        if estimated_count + (cost as f64) <= limit as f64 {
            state.curr_count += cost;
            let remaining = (limit as f64 - (estimated_count + cost as f64)).max(0.0) as u64;
            
            RateLimitDecision {
                allowed: true,
                limit,
                remaining,
                reset_after: Duration::from_secs_f64((window_secs - curr_elapsed).max(0.1)),
            }
        } else {
            let remaining = (limit as f64 - estimated_count).max(0.0) as u64;

            RateLimitDecision {
                allowed: false,
                limit,
                remaining,
                reset_after: Duration::from_secs_f64((window_secs - curr_elapsed).max(0.1)),
            }
        }
    }
}
