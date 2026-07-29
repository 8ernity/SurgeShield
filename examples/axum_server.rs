use axum::{routing::get, Json, Router};
use rust_rate_limiter::{
    config::KeyExtractor,
    init_prometheus,
    middleware::RateLimiterLayer,
    render_dashboard,
    store::MemoryStore,
};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::time::Duration;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .init();

    // 1. Initialize Prometheus Exporter Recorder
    let prometheus_handle = init_prometheus().expect("Failed to initialize Prometheus exporter");

    // 2. Create Token Bucket store: Max 5 requests burst, refills 1 token per second
    let token_bucket_store = MemoryStore::new_token_bucket(5, 1.0);
    let public_limiter = RateLimiterLayer::new(token_bucket_store, KeyExtractor::ClientIp);

    // 3. Create Sliding Window store for sensitive routes: Max 2 requests per 10 seconds window
    let sliding_window_store = MemoryStore::new_sliding_window(2, Duration::from_secs(10));
    let auth_limiter = RateLimiterLayer::new(sliding_window_store, KeyExtractor::RoutePath);

    // Rate-limited public API routes
    let public_routes = Router::new()
        .route("/api/public", get(public_handler))
        .layer(public_limiter);

    // Rate-limited auth routes
    let auth_routes = Router::new()
        .route("/api/login", get(login_handler))
        .layer(auth_limiter);

    // Combine application routes with observability routes (/metrics and /dashboard)
    let app = Router::new()
        .merge(public_routes)
        .merge(auth_routes)
        .route("/metrics", get(move || async move { prometheus_handle.render() }))
        .route("/dashboard", get(render_dashboard));

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("🚀 SurgeShield Server running on http://{}", addr);
    println!("   - 🛡️ Public API:     http://127.0.0.1:3000/api/public (5 req burst, 1 req/sec)");
    println!("   - 🛡️ Login API:      http://127.0.0.1:3000/api/login  (2 req / 10s window)");
    println!("   - 📊 Prometheus:     http://127.0.0.1:3000/metrics");
    println!("   - 🖥️ Live Dashboard:  http://127.0.0.1:3000/dashboard");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn public_handler() -> Json<Value> {
    Json(json!({
        "status": "success",
        "message": "Welcome to the public API endpoint!"
    }))
}

async fn login_handler() -> Json<Value> {
    Json(json!({
        "status": "success",
        "message": "Authentication endpoint reached."
    }))
}
