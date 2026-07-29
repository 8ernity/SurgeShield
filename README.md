# 🛡️ SurgeShield (`surgeshield`)

> **A high-performance, asynchronous, lock-free rate limiter library, Prometheus exporter, and Tower/Axum middleware built in Rust.**

[![Rust 2021](https://img.shields.io/badge/Rust-2021-orange.svg?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![Build Status](https://img.shields.io/badge/build-passing-brightgreen.svg?style=flat-square)]()
[![Platform: Cross--Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey.svg?style=flat-square)]()

---

## 📌 Overview

**SurgeShield** is an invisible, production-ready rate limiting engine and observability stack designed for high-concurrency web services, microservices, and API gateways in Rust. It protects web applications against denial-of-service (DoS) attacks, brute-force exploits, and sudden traffic spikes without introducing garbage collection delays or global locks.

By combining **DashMap** lock-free concurrent hash maps, **Prometheus OpenMetrics telemetry**, an **embedded live visual Web Dashboard**, and **Tokio's async runtime**, SurgeShield delivers sub-millisecond rate limit decisions and real-time observability.

---

## ✨ Key Features

* 🚀 **High Throughput & Lock-Free State**: Built on `DashMap` for concurrent, non-blocking evaluation across all CPU cores.
* 🧮 **Dual Rate Limiting Engines**:
  * **Token Bucket Algorithm**: Perfect for bursty traffic with smooth floating-point token replenishment.
  * **Sliding Window Counter**: Eliminates window-boundary burst exploits using weighted window estimation.
* 🖥️ **Embedded Live Telemetry Dashboard (`GET /dashboard`)**: Zero-dependency, single-page dark-mode Web UI featuring real-time Chart.js graphs showing live RPS, allowed/blocked traffic breakdown, and evaluation latency.
* 📊 **Prometheus Metrics Exporter (`GET /metrics`)**: Exposes standard OpenMetrics format:
  * `surgeshield_requests_allowed_total` (counter)
  * `surgeshield_requests_blocked_total` (counter for 429 status)
  * `surgeshield_active_keys` (gauge)
  * `surgeshield_evaluation_duration_seconds` (histogram)
* 📉 **1-Click Grafana Template**: Pre-built `dashboards/grafana_surgeshield.json` dashboard configuration ready for instant Grafana import.
* 🔑 **Flexible Key Extraction Strategies**:
  * **Client IP Address** (Extracts automatically from `X-Forwarded-For`, `X-Real-IP`, or peer connection).
  * **HTTP Headers** (Limit by `Authorization` tokens, `X-API-Key`, or custom headers).
  * **Route URI Path** (Apply strict limits on sensitive endpoints like `/api/login`).
  * **Composite Keys** (Combine IP + Route Path or User ID + Route Path).
* 🧹 **Automated Background TTL Eviction**: Spawns a background worker (`tokio::spawn`) to sweep and purge inactive client states, preventing memory leaks over long runtimes.
* 🌐 **Seamless Tower / Axum Middleware**: Integrates natively as a `Tower::Layer` in Axum, Hyper, or any Tower-compatible service stack.
* 📜 **Standards-Compliant HTTP Headers**: Automatically injects `X-RateLimit-Limit`, `X-RateLimit-Remaining`, `X-RateLimit-Reset`, and `Retry-After` headers.

---

## 🏗️ System Architecture

```mermaid
graph TD
    Client[Client Request] --> MW[SurgeShield Middleware Layer]
    MW --> Metrics[Record Prometheus Telemetry]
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

    Prometheus[Prometheus Server] -->|Scrapes GET /metrics| MetricsEndpoint[Prometheus Endpoint /metrics]
    Browser[Web Browser] -->|Views GET /dashboard| UI[Embedded Telemetry Web UI]
```

---

## 🚀 Quick Start

### 1. Add Dependency

Add `rust_rate_limiter` to your `Cargo.toml`:

```toml
[dependencies]
rust_rate_limiter = { git = "https://github.com/8ernity/SurgeShield.git" }
tokio = { version = "1.38", features = ["full"] }
axum = "0.7"
```

### 2. Integration Example

```rust
use axum::{routing::get, Json, Router};
use rust_rate_limiter::{
    config::KeyExtractor,
    init_prometheus,
    middleware::RateLimiterLayer,
    render_dashboard,
    store::MemoryStore,
};
use serde_json::{json, Value};
use std::time::Duration;

#[tokio::main]
async fn main() {
    // 1. Initialize Prometheus Telemetry Exporter
    let prometheus_handle = init_prometheus().unwrap();

    // 2. Create Token Bucket store (Max 5 request burst, refills 1 token/sec)
    let store = MemoryStore::new_token_bucket(5, 1.0);
    let rate_limiter = RateLimiterLayer::new(store, KeyExtractor::ClientIp);

    // 3. Application Routes
    let app_routes = Router::new()
        .route("/api/data", get(data_handler))
        .layer(rate_limiter);

    // 4. Combine Application & Observability Routes (/metrics and /dashboard)
    let app = Router::new()
        .merge(app_routes)
        .route("/metrics", get(move || async move { prometheus_handle.render() }))
        .route("/dashboard", get(render_dashboard));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.unwrap();
    println!("🚀 Server running on http://127.0.0.1:3000");
    println!("   - 🖥️ Live Telemetry Dashboard: http://127.0.0.1:3000/dashboard");
    println!("   - 📊 Prometheus Endpoint:       http://127.0.0.1:3000/metrics");
    
    axum::serve(listener, app).await.unwrap();
}

async fn data_handler() -> Json<Value> {
    Json(json!({ "status": "success", "message": "Resource accessed!" }))
}
```

---

## 🖥️ Live Embedded Telemetry Dashboard (`GET /dashboard`)

Open `http://localhost:3000/dashboard` in any web browser to view the real-time visual UI:

* **Live Request Counters**: Real-time counter for Allowed (200 OK) vs Blocked (429 Rate Limited) requests.
* **Interactive Chart.js Graph**: Live line chart plotting throughput trends per second.
* **Traffic Breakdown**: Doughnut chart showing the percentage of blocked traffic.
* **Evaluation Latency**: Live microsecond calculation speed metric.

---

## 📊 Prometheus & Grafana Integration

### 1. Prometheus Scraping (`GET /metrics`)
Exposes standard metrics format:

```text
# HELP surgeshield_requests_allowed_total Total number of allowed requests
# TYPE surgeshield_requests_allowed_total counter
surgeshield_requests_allowed_total{key_id="127.0.0.1"} 42

# HELP surgeshield_requests_blocked_total Total number of blocked 429 requests
# TYPE surgeshield_requests_blocked_total counter
surgeshield_requests_blocked_total{key_id="127.0.0.1"} 8

# HELP surgeshield_evaluation_duration_seconds Rate limit evaluation latency in seconds
# TYPE surgeshield_evaluation_duration_seconds summary
```

### 2. 1-Click Grafana Dashboard Import
Import `dashboards/grafana_surgeshield.json` directly into Grafana to get instant visual panels for Allowed vs Blocked RPS, Active Keys Gauge, and Traffic Flow.

---

## 🧪 Testing

Execute the test suite covering unit math, 100-thread concurrency, and Axum middleware integration:

```bash
cargo test
```

Run the live example server:

```bash
cargo run --example axum_server
```

Test requests in PowerShell:
```powershell
1..15 | ForEach-Object { 
    try { (Invoke-WebRequest -Uri "http://127.0.0.1:3000/api/public" -UseBasicParsing).StatusCode } 
    catch { $_.Exception.Response.StatusCode.value__ } 
}
```

---

## 📁 Repository Structure

```text
D:\Projects\rust_rate_limiter/
├── Cargo.toml               # Project manifest & dependencies
├── README.md                # Project documentation
├── .gitignore               # Git build artifact exclusions
├── .vscode/
│   └── settings.json        # VS Code workspace exclusions
├── dashboards/
│   └── grafana_surgeshield.json # 1-Click Grafana dashboard template
├── src/
│   ├── lib.rs               # Main library entry point & exports
│   ├── error.rs             # Custom Error types and Result alias
│   ├── config.rs            # KeyExtractor enum & configuration rules
│   ├── metrics/             # Prometheus telemetry exporter & counters
│   │   └── mod.rs
│   ├── dashboard/           # Embedded HTML/JS visual web dashboard
│   │   └── mod.rs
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
│   └── axum_server.rs       # Complete, runnable Axum web server with /metrics & /dashboard
└── tests/
    ├── engine_tests.rs      # Unit tests for algorithms & refill logic
    ├── concurrency_tests.rs # 100-thread multi-threaded stress tests
    └── middleware_tests.rs  # Axum HTTP integration & header tests
```

---

## 📄 License

Distributed under the **MIT License**. See `LICENSE` for more information.

<p align="center">
  Crafted with ❤️ and 🦀 Rust by <a href="https://github.com/8ernity">8ernity</a>
</p>
