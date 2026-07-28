use std::sync::Arc;
use http::Request;

/// Strategy for extracting unique client identification key from incoming HTTP requests.
#[derive(Clone)]
pub enum KeyExtractor {
    /// Extract IP address from standard headers (X-Forwarded-For, X-Real-IP)
    ClientIp,
    /// Extract value of a specific HTTP Header (e.g., "Authorization", "X-API-Key")
    Header(String),
    /// Extract URI route path (e.g., "/api/login")
    RoutePath,
    /// Combine multiple extractors into a colon-separated composite key (e.g. "IP:Path")
    Composite(Vec<KeyExtractor>),
    /// Custom closure extractor function
    Custom(Arc<dyn Fn(&Request<()>) -> Option<String> + Send + Sync>),
}

impl std::fmt::Debug for KeyExtractor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ClientIp => write!(f, "KeyExtractor::ClientIp"),
            Self::Header(h) => write!(f, "KeyExtractor::Header({})", h),
            Self::RoutePath => write!(f, "KeyExtractor::RoutePath"),
            Self::Composite(v) => write!(f, "KeyExtractor::Composite({:?})", v),
            Self::Custom(_) => write!(f, "KeyExtractor::Custom(<closure>)"),
        }
    }
}

impl KeyExtractor {
    /// Extract rate limit key string from request
    pub fn extract<B>(&self, req: &Request<B>) -> Option<String> {
        match self {
            KeyExtractor::ClientIp => {
                // Check X-Forwarded-For header
                if let Some(forwarded) = req.headers().get("X-Forwarded-For") {
                    if let Ok(s) = forwarded.to_str() {
                        if let Some(first_ip) = s.split(',').next() {
                            return Some(first_ip.trim().to_string());
                        }
                    }
                }
                // Check X-Real-IP header
                if let Some(real_ip) = req.headers().get("X-Real-IP") {
                    if let Ok(s) = real_ip.to_str() {
                        return Some(s.trim().to_string());
                    }
                }
                // Fallback default
                Some("127.0.0.1".to_string())
            }
            KeyExtractor::Header(header_name) => {
                req.headers()
                    .get(header_name)
                    .and_then(|val| val.to_str().ok())
                    .map(|s| s.to_string())
            }
            KeyExtractor::RoutePath => Some(req.uri().path().to_string()),
            KeyExtractor::Composite(extractors) => {
                let parts: Vec<String> = extractors
                    .iter()
                    .filter_map(|ext| ext.extract(req))
                    .collect();
                if parts.is_empty() {
                    None
                } else {
                    Some(parts.join(":"))
                }
            }
            KeyExtractor::Custom(func) => {
                // Construct unit body request reference for inspection
                let (parts, _) = req.struct_ref();
                let dummy_req = Request::from_parts(parts, ());
                func(&dummy_req)
            }
        }
    }
}

trait StructRef {
    fn struct_ref(&self) -> (http::request::Parts, ());
}

impl<B> StructRef for Request<B> {
    fn struct_ref(&self) -> (http::request::Parts, ()) {
        let (parts, _) = Request::new(()).into_parts();
        let mut clone_parts = parts;
        clone_parts.method = self.method().clone();
        clone_parts.uri = self.uri().clone();
        clone_parts.version = self.version();
        clone_parts.headers = self.headers().clone();
        (clone_parts, ())
    }
}
