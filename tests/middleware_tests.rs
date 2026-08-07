use axum::{routing::get, Router};
use http::{Request, StatusCode};
use http_body_util::BodyExt;
use rust_rate_limiter::{config::KeyExtractor, middleware::RateLimiterLayer, store::MemoryStore};
use tower::ServiceExt;

#[tokio::test]
async fn test_axum_middleware_rate_limiting() {
    // 2 requests capacity limit
    let store = MemoryStore::new_token_bucket(2, 0.0);
    let layer = RateLimiterLayer::new(store, KeyExtractor::ClientIp);

    let app = Router::new()
        .route("/test", get(|| async { "Hello World" }))
        .layer(layer);

    // Request 1: Should succeed (200 OK)
    let req1 = Request::builder()
        .uri("/test")
        .body(axum::body::Body::empty())
        .unwrap();
    let res1 = app.clone().oneshot(req1).await.unwrap();
    assert_eq!(res1.status(), StatusCode::OK);
    assert_eq!(res1.headers().get("X-RateLimit-Limit").unwrap(), "2");
    assert_eq!(res1.headers().get("X-RateLimit-Remaining").unwrap(), "1");

    // Request 2: Should succeed (200 OK)
    let req2 = Request::builder()
        .uri("/test")
        .body(axum::body::Body::empty())
        .unwrap();
    let res2 = app.clone().oneshot(req2).await.unwrap();
    assert_eq!(res2.status(), StatusCode::OK);
    assert_eq!(res2.headers().get("X-RateLimit-Remaining").unwrap(), "0");

    // Request 3: Should be rate limited (429 Too Many Requests)
    let req3 = Request::builder()
        .uri("/test")
        .body(axum::body::Body::empty())
        .unwrap();
    let res3 = app.clone().oneshot(req3).await.unwrap();
    assert_eq!(res3.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(res3.headers().contains_key("Retry-After"));

    let body_bytes = res3.into_body().collect().await.unwrap().to_bytes();
    let body_str = String::from_utf8(body_bytes.to_vec()).unwrap();
    assert!(body_str.contains("Rate limit exceeded"));
}
