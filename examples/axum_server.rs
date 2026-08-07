use axum::{routing::get, Json, Router};
use rust_rate_limiter::{
    config::KeyExtractor,
    init_prometheus,
    middleware::RateLimiterLayer,
    render_dashboard,
    store::{MemoryStore, RedisStore},
    ConfigHandle,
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

    // 2. Load Hot-Reloadable Configuration (surgeshield.toml)
    let config_handle = ConfigHandle::from_file("surgeshield.toml").unwrap_or_else(|_| {
        ConfigHandle::from_file("surgeshield.toml").expect("Failed to load surgeshield.toml")
    });
    config_handle.start_auto_reload(Duration::from_secs(1));
    let initial_cfg = config_handle.get();

    // 3. Determine Storage Backend (Redis Cluster vs In-Memory)
    let redis_url_env = std::env::var("REDIS_URL").ok();

    let (public_limiter, auth_limiter, mode_label) = match redis_url_env {
        Some(ref url) => {
            println!("🔌 Connecting to Distributed Redis at {}...", url);
            let redis_public = RedisStore::new(
                url,
                initial_cfg.rate_limiter.capacity,
                initial_cfg.rate_limiter.refill_rate_per_sec,
            )
            .await
            .expect("Failed to connect to Redis server!");

            let redis_auth = RedisStore::new(url, 2, 0.2)
                .await
                .expect("Failed to connect to Redis server!")
                .with_prefix("surgeshield:auth:");

            (
                RateLimiterLayer::new(redis_public, KeyExtractor::ClientIp).with_default_jail(),
                RateLimiterLayer::new(redis_auth, KeyExtractor::RoutePath),
                format!("Distributed Redis Mode ({})", url),
            )
        }
        None => {
            let token_bucket_store = MemoryStore::new_token_bucket(
                initial_cfg.rate_limiter.capacity,
                initial_cfg.rate_limiter.refill_rate_per_sec,
            );
            let sliding_window_store = MemoryStore::new_sliding_window(2, Duration::from_secs(10));
            (
                RateLimiterLayer::new(token_bucket_store, KeyExtractor::ClientIp)
                    .with_default_jail(),
                RateLimiterLayer::new(sliding_window_store, KeyExtractor::RoutePath),
                "Local In-Memory Mode".to_string(),
            )
        }
    };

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
        .route(
            "/metrics",
            get(move || async move { prometheus_handle.render() }),
        )
        .route("/dashboard", get(render_dashboard));

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("🚀 SurgeShield Server running on http://{}", addr);
    println!("   - ⚡ Engine Mode:   {}", mode_label);
    println!("   - 🔄 Config File:   surgeshield.toml (Hot-Reload Enabled)");
    println!(
        "   - 🛡️ Public API:     http://127.0.0.1:3000/api/public (Capacity: {}, Refill: {}/s)",
        initial_cfg.rate_limiter.capacity, initial_cfg.rate_limiter.refill_rate_per_sec
    );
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
