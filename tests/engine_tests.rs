use rust_rate_limiter::engine::{
    TokenBucketEngine, TokenBucketState, SlidingWindowEngine, SlidingWindowState,
};
use std::thread;
use std::time::Duration;

#[test]
fn test_token_bucket_burst_and_refill() {
    let engine = TokenBucketEngine::new(3, 2.0); // 3 capacity, 2 tokens/sec
    let mut state = TokenBucketState::new(3);

    // Consume 3 tokens
    let d1 = engine.evaluate_state(&mut state, 1);
    assert!(d1.allowed);
    assert_eq!(d1.remaining, 2);

    let d2 = engine.evaluate_state(&mut state, 1);
    assert!(d2.allowed);
    assert_eq!(d2.remaining, 1);

    let d3 = engine.evaluate_state(&mut state, 1);
    assert!(d3.allowed);
    assert_eq!(d3.remaining, 0);

    // 4th request must be rejected
    let d4 = engine.evaluate_state(&mut state, 1);
    assert!(!d4.allowed);

    // Sleep 1.1s -> refills ~2 tokens
    thread::sleep(Duration::from_millis(1100));

    let d5 = engine.evaluate_state(&mut state, 1);
    assert!(d5.allowed, "Token should have refilled");
}

#[test]
fn test_sliding_window_counter() {
    let engine = SlidingWindowEngine::new(2, Duration::from_secs(1));
    let mut state = SlidingWindowState::new();

    let d1 = engine.evaluate_state(&mut state, 1);
    assert!(d1.allowed);

    let d2 = engine.evaluate_state(&mut state, 1);
    assert!(d2.allowed);

    let d3 = engine.evaluate_state(&mut state, 1);
    assert!(!d3.allowed, "Exceeds max requests in 1s window");

    // Sleep 1.6s to allow weighted sliding window count to decay
    thread::sleep(Duration::from_millis(1600));

    let d4 = engine.evaluate_state(&mut state, 1);
    assert!(d4.allowed, "New window permits requests again");
}
