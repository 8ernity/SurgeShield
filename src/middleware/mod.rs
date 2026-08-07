pub mod headers;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use bytes::Bytes;
use http::{Request, Response, StatusCode};
use tower_layer::Layer;
use tower_service::Service;

use crate::config::KeyExtractor;
use crate::jail::JailManager;
use crate::middleware::headers::inject_rate_limit_headers;
use crate::store::RateLimitStore;

/// Tower Layer for injecting Rate Limiting middleware into HTTP service stack.
#[derive(Clone)]
pub struct RateLimiterLayer {
    store: Arc<dyn RateLimitStore>,
    key_extractor: KeyExtractor,
    jail: Option<JailManager>,
}

impl RateLimiterLayer {
    /// Create a new RateLimiterLayer with specified storage backend and key extractor strategy
    pub fn new<S: RateLimitStore>(store: S, key_extractor: KeyExtractor) -> Self {
        Self {
            store: Arc::new(store),
            key_extractor,
            jail: None,
        }
    }

    /// Enable dynamic IP blacklisting and jail policy
    pub fn with_jail(mut self, jail: JailManager) -> Self {
        self.jail = Some(jail);
        self
    }

    /// Enable default dynamic IP blacklisting (5 consecutive 429s -> 60s ban)
    pub fn with_default_jail(self) -> Self {
        self.with_jail(JailManager::default_manager())
    }
}

impl<S> Layer<S> for RateLimiterLayer {
    type Service = RateLimiterService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RateLimiterService {
            inner,
            store: Arc::clone(&self.store),
            key_extractor: self.key_extractor.clone(),
            jail: self.jail.clone(),
        }
    }
}

/// Tower Service implementation for rate limiting
#[derive(Clone)]
pub struct RateLimiterService<S> {
    inner: S,
    store: Arc<dyn RateLimitStore>,
    key_extractor: KeyExtractor,
    jail: Option<JailManager>,
}

impl<S, ReqBody, ResBody> Service<Request<ReqBody>> for RateLimiterService<S>
where
    S: Service<Request<ReqBody>, Response = Response<ResBody>> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Error: Send + 'static,
    ReqBody: Send + 'static,
    ResBody: From<Bytes> + Send + 'static,
{
    type Response = Response<ResBody>;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<ReqBody>) -> Self::Future {
        let mut inner = self.inner.clone();
        let store = Arc::clone(&self.store);
        let key_extractor = self.key_extractor.clone();
        let jail = self.jail.clone();

        Box::pin(async move {
            let key = key_extractor
                .extract(&req)
                .unwrap_or_else(|| "unknown".to_string());

            // 1. Check if key is currently jailed (banned)
            if let Some(ref jail_mgr) = jail {
                if let Some(remaining) = jail_mgr.is_jailed(&key) {
                    crate::metrics::record_jailed(&key);
                    let ban_secs = remaining.as_secs().max(1);
                    let json_payload = serde_json::json!({
                        "error": "Forbidden",
                        "message": format!("Client key '{}' is currently jailed due to repeated rate-limit violations. Retry after {} seconds.", key, ban_secs),
                        "jail_remaining_secs": ban_secs
                    }).to_string();

                    let response = Response::builder()
                        .status(StatusCode::FORBIDDEN)
                        .header(http::header::CONTENT_TYPE, "application/json")
                        .body(ResBody::from(Bytes::from(json_payload)))
                        .unwrap();

                    return Ok(response);
                }
            }

            // 2. Perform Rate Limit Evaluation
            let start = std::time::Instant::now();
            let result = store.check_and_consume(&key, 1).await;
            let duration = start.elapsed();
            crate::metrics::record_duration(duration.as_secs_f64());

            match result {
                Ok(decision) => {
                    if decision.allowed {
                        crate::metrics::record_allowed(&key);
                        if let Some(ref jail_mgr) = jail {
                            jail_mgr.record_success(&key);
                        }
                        let mut response = inner.call(req).await?;
                        inject_rate_limit_headers(response.headers_mut(), &decision);
                        Ok(response)
                    } else {
                        crate::metrics::record_blocked(&key);
                        if let Some(ref jail_mgr) = jail {
                            jail_mgr.record_violation(&key);
                        }
                        // Rate limit exceeded: return HTTP 429 Too Many Requests response
                        let retry_after = decision.reset_after.as_secs().max(1);
                        let json_payload = serde_json::json!({
                            "error": "Too Many Requests",
                            "message": format!("Rate limit exceeded for key '{}'. Retry after {} seconds.", key, retry_after),
                            "retry_after_secs": retry_after
                        }).to_string();

                        let mut response = Response::builder()
                            .status(StatusCode::TOO_MANY_REQUESTS)
                            .header(http::header::CONTENT_TYPE, "application/json")
                            .body(ResBody::from(Bytes::from(json_payload)))
                            .unwrap();

                        inject_rate_limit_headers(response.headers_mut(), &decision);
                        Ok(response)
                    }
                }
                Err(_) => {
                    // Fallback pass-through on internal store error
                    inner.call(req).await
                }
            }
        })
    }
}
