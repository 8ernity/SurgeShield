use axum::{routing::get, Json, Router};
use rust_rate_limiter::{
    config::KeyExtractor,
    middleware::RateLimiterLayer,
    store::RedisStore,
};
use serde_json::{json, Value};
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    // 1. Connect to local Redis running on port 6379
    // Config: 5 request burst limit, refills 1 token per second across all nodes
    let redis_url = "redis://127.0.0.1:6379/";
    println!("🔌 Connecting to Redis cluster at {}...", redis_url);

    let redis_store = RedisStore::new(redis_url, 5, 1.0)
        .await
        .expect("Failed to connect to Redis server!");

    // 2. Wrap RedisStore in RateLimiterLayer middleware using Client IP
    let rate_limiter = RateLimiterLayer::new(redis_store, KeyExtractor::ClientIp);

    // 3. Application Route
    let app = Router::new()
        .route("/api/cluster", get(cluster_handler))
        .layer(rate_limiter);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("🚀 Redis Distributed Server running on http://{}", addr);
    println!("   - Try GET http://127.0.0.1:3000/api/cluster (5 req burst, 1 req/sec)");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn cluster_handler() -> Json<Value> {
    Json(json!({
        "status": "success",
        "message": "Hello from Redis-protected cluster service!"
    }))
}
