use rust_rate_limiter::store::{MemoryStore, RateLimitStore};
use std::sync::Arc;
use tokio::task;

#[tokio::test]
async fn test_high_concurrency_token_bucket() {
    // Capacity of 50 tokens, zero refill during instant burst
    let store = Arc::new(MemoryStore::new_token_bucket(50, 0.0));
    let mut handles = vec![];

    // Spawn 100 concurrent tasks competing for 50 tokens
    for _ in 0..100 {
        let store_clone = Arc::clone(&store);
        let handle = task::spawn(async move {
            let decision = store_clone.check_and_consume("user_123", 1).await.unwrap();
            decision.allowed
        });
        handles.push(handle);
    }

    let mut allowed_count = 0;
    let mut rejected_count = 0;

    for handle in handles {
        if handle.await.unwrap() {
            allowed_count += 1;
        } else {
            rejected_count += 1;
        }
    }

    assert_eq!(allowed_count, 50, "Exactly 50 requests must be allowed");
    assert_eq!(rejected_count, 50, "Exactly 50 requests must be rejected");
}
