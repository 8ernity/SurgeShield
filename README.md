# 🛡️ SurgeShield (`surgeshield`)

> **A high-performance, asynchronous, lock-free rate limiter library and Tower/Axum middleware built in Rust.**

[![Rust 2021](https://img.shields.io/badge/Rust-2021-orange.svg?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![Build Status](https://img.shields.io/badge/build-passing-brightgreen.svg?style=flat-square)]()
[![Platform: Cross--Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey.svg?style=flat-square)]()

---

## 📌 Overview

**SurgeShield** is an invisible, production-ready rate limiting middleware designed for modern high-concurrency web services, microservices, and API gateways built in Rust. It protects web applications against denial-of-service (DoS) attacks, brute-force exploits, and sudden traffic spikes without introducing garbage collection delays or global locks.

By leveraging **zero-cost abstractions**, **DashMap** lock-free concurrent hash maps, and **Tokio's async runtime**, SurgeShield handles tens of thousands of concurrent requests per second with sub-millisecond evaluation latency.

---

## ✨ Key Features

* 🚀 **High Throughput & Lock-Free State**: Built on top of `DashMap` for concurrent, non-blocking evaluation across multiple CPU cores.
* 🧮 **Dual Algorithm Engines**:
  * **Token Bucket Algorithm**: Perfect for bursty traffic with smooth floating-point token replenishment.
  * **Sliding Window Counter**: Eliminates window-boundary burst exploits using weighted window estimation.
* 🔑 **Flexible Key Extraction Strategies**:
  * **Client IP Address** (Extracts automatically from `X-Forwarded-For`, `X-Real-IP`, or peer connection).
  * **HTTP Headers** (Limit by `Authorization` tokens, `X-API-Key`, or custom headers).
  * **Route URI Path** (Apply strict limits on sensitive endpoints like `/api/login`).
  * **Composite Keys** (Combine IP + Route Path or User ID + Route Path).
* 🧹 **Automated Background TTL Eviction**: Spawns a lightweight background worker (`tokio::spawn`) to sweep and purge inactive client states, preventing memory leaks over long runtimes.
* 🌐 **Seamless Tower / Axum Middleware**: Integrates natively as a `Tower::Layer` in Axum, Hyper, or any Tower-compatible service stack.
* 📜 **Standards-Compliant HTTP Headers**: Automatically injects `X-RateLimit-Limit`, `X-RateLimit-Remaining`, `X-RateLimit-Reset`, and `Retry-After` headers into HTTP responses.

---

## 🏗️ System Architecture

```mermaid
graph TD
    Client[Client Request] --> MW[SurgeShield Middleware Layer]
    MW --> KeyExt[Key Extractor]
    KeyExt -->|Extracts IP / API Key / Path| Store[In-Memory Store / DashMap]
    
    Store --> Engine{Rate Limit Engine}
    Engine -->|Token Bucket| TB[Check Available Tokens]
    Engine -->|Sliding Window| SW[Check Weighted Window Count]
    
    TB -->|Quota Available| Pass[Allow Request - 200 OK + Inject X-RateLimit Headers]
    SW -->|Quota Available| Pass
    
    TB -->|Quota Exceeded| Reject[Block Request - 429 Too Many Requests + Retry-After]
    SW -->|Quota Exceeded| Reject

    Pass --> AppRoute[Your Application Route Handler]
    Reject --> Client
```

---

## 🚀 Quick Start

### 1. Add Dependency

Add `surgeshield` (or `rust_rate_limiter`) to your `Cargo.toml`:

```toml
[dependencies]
rust_rate_limiter = { git = "https://github.com/8ernity/SurgeShield.git" }
tokio = { version = "1.38", features = ["full"] }
axum = "0.7"
```

### 2. Integration with Axum Web Server

```rust
use axum::{routing::get, Json, Router};
use rust_rate_limiter::{
    config::KeyExtractor,
    middleware::RateLimiterLayer,
    store::MemoryStore,
};
use serde_json::{json, Value};
use std::time::Duration;

#[tokio::main]
async fn main() {
    // 1. Create a Token Bucket store: Max 5 request burst, refills 1 token/sec
    let store = MemoryStore::new_token_bucket(5, 1.0);

    // 2. Create the RateLimiter middleware layer extracting Client IP
    let rate_limiter_middleware = RateLimiterLayer::new(store, KeyExtractor::ClientIp);

    // 3. Attach middleware layer to your Axum router
    let app = Router::new()
        .route("/api/data", get(data_handler))
        .layer(rate_limiter_middleware);

    // 4. Start HTTP Server
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.unwrap();
    println!("🚀 Server running on http://127.0.0.1:3000");
    axum::serve(listener, app).await.unwrap();
}

async fn data_handler() -> Json<Value> {
    Json(json!({
        "status": "success",
        "message": "Protected resource accessed successfully!"
    }))
}
```

---

## 🛠️ Usage Examples & Patterns

### A. Route-Specific Rate Limits

Apply different rate limiting rules to public endpoints vs. sensitive authentication routes:

```rust
use rust_rate_limiter::{MemoryStore, RateLimiterLayer, KeyExtractor};
use std::time::Duration;
use axum::{Router, routing::get};

fn create_app() -> Router {
    // Public API: 100 requests burst limit, 10 tokens/sec refill by Client IP
    let public_store = MemoryStore::new_token_bucket(100, 10.0);
    let public_layer = RateLimiterLayer::new(public_store, KeyExtractor::ClientIp);

    // Strict Auth API: Max 3 requests per 60-second sliding window by Route Path
    let auth_store = MemoryStore::new_sliding_window(3, Duration::from_secs(60));
    let auth_layer = RateLimiterLayer::new(auth_store, KeyExtractor::RoutePath);

    let public_routes = Router::new()
        .route("/api/posts", get(|| async { "Posts" }))
        .layer(public_layer);

    let auth_routes = Router::new()
        .route("/api/login", get(|| async { "Login" }))
        .layer(auth_layer);

    Router::new()
        .merge(public_routes)
        .merge(auth_routes)
}
```

### B. Header & API Key Rate Limiting

Rate limit requests based on client `Authorization` or `X-API-Key` headers:

```rust
use rust_rate_limiter::{MemoryStore, RateLimiterLayer, KeyExtractor};

// Limit clients based on their API Key header
let store = MemoryStore::new_token_bucket(50, 5.0);
let api_key_layer = RateLimiterLayer::new(store, KeyExtractor::Header("X-API-Key".to_string()));
```

---

## 📊 HTTP Response Headers

When enabled, SurgeShield automatically injects RFC-compliant HTTP headers into every response:

#### Successful Request (`HTTP 200 OK`):
```http
HTTP/1.1 200 OK
Content-Type: application/json
X-RateLimit-Limit: 10
X-RateLimit-Remaining: 9
X-RateLimit-Reset: 0
```

#### Rate Limited Request (`HTTP 429 Too Many Requests`):
```http
HTTP/1.1 429 Too Many Requests
Content-Type: application/json
X-RateLimit-Limit: 10
X-RateLimit-Remaining: 0
X-RateLimit-Reset: 5
Retry-After: 5

{
  "error": "Too Many Requests",
  "message": "Rate limit exceeded for key '127.0.0.1'. Retry after 5 seconds.",
  "retry_after_secs": 5
}
```

---

## 📁 Repository Structure

```text
D:\Projects\rust_rate_limiter/
├── Cargo.toml               # Project manifest & dependencies
├── README.md                # Project documentation
├── .gitignore               # Git build artifact exclusions
├── src/
│   ├── lib.rs               # Main library entry point & exports
│   ├── error.rs             # Custom Error types and Result alias
│   ├── config.rs            # KeyExtractor enum & configuration rules
│   ├── engine/              # Core rate limiter algorithm implementations
│   │   ├── mod.rs           # Engine traits & decision outcome types
│   │   ├── token_bucket.rs  # Token Bucket algorithm
│   │   └── sliding_window.rs# Sliding Window Counter algorithm
│   ├── store/               # Storage layer abstractions
│   │   ├── mod.rs           # RateLimitStore async trait
│   │   └── memory.rs        # DashMap in-memory store + background TTL worker
│   └── middleware/          # Tower & Axum middleware integration
│       ├── mod.rs           # Tower Layer & Service implementations
│       └── headers.rs       # HTTP header injection logic
├── examples/
│   └── axum_server.rs       # Complete, runnable Axum web server example
└── tests/
    ├── engine_tests.rs      # Unit tests for algorithms & refill logic
    ├── concurrency_tests.rs # 100-thread multi-threaded stress tests
    └── middleware_tests.rs  # Axum HTTP integration & header tests
```

---

## 🧪 Testing & Benchmarking

SurgeShield comes with a comprehensive test suite covering unit math, heavy multi-threaded race conditions, and live HTTP middleware scenarios.

To execute the test suite:

```bash
cargo test
```

To run the interactive example server:

```bash
cargo run --example axum_server
```

---

## 🤝 Contributing

Contributions, issue reports, and feature requests are welcome! Feel free to check the [Issues page](https://github.com/8ernity/SurgeShield/issues).

1. Fork the Project
2. Create your Feature Branch (`git checkout -b feature/AmazingFeature`)
3. Commit your Changes (`git commit -m 'Add some AmazingFeature'`)
4. Push to the Branch (`git push origin feature/AmazingFeature`)
5. Open a Pull Request

---

## 📄 License

Distributed under the **MIT License**. See `LICENSE` for more information.

---

<p align="center">
  Crafted with ❤️ and 🦀 Rust by <a href="https://github.com/8ernity">8ernity</a>
</p>
