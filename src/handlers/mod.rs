use may_minihttp::{Request, Response};
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

type HandlerResult = io::Result<()>;

static REQUEST_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn generate_request_id() -> String {
    let count = REQUEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("req_{}_{}", ts, count)
}

pub(crate) fn add_default_headers(rsp: &mut Response<'_>) {
    rsp.header("Content-Type: application/json");
    rsp.header("Access-Control-Allow-Origin: *");
    rsp.header("Access-Control-Allow-Methods: GET, POST, PUT, DELETE, OPTIONS");
    rsp.header("Access-Control-Allow-Headers: Content-Type, Authorization, X-Request-ID");
}

pub(crate) fn send_json<T: serde::Serialize>(
    rsp: &mut Response<'_>,
    code: usize,
    msg: &'static str,
    data: &T,
) -> io::Result<()> {
    let json = serde_json::to_string(data)
        .map_err(|e| io::Error::other(format!("JSON serialize error: {}", e)))?;
    rsp.status_code(code, msg);
    add_default_headers(rsp);
    rsp.body_vec(json.into_bytes());
    Ok(())
}

pub(crate) fn send_error(
    rsp: &mut Response<'_>,
    code: usize,
    msg: &'static str,
    error_code: impl Into<String>,
    message: impl Into<String>,
    field: Option<String>,
) -> io::Result<()> {
    let err_payload = ApiErrorResponse {
        error: ErrorDetails {
            code: error_code.into(),
            message: message.into(),
            field,
        },
    };
    send_json(rsp, code, msg, &err_payload)
}

pub(crate) fn parse_json_body<T: serde::de::DeserializeOwned>(
    req: Request<'_, '_, '_>,
) -> Result<T, String> {
    let mut reader = req.body();
    serde_json::from_reader(&mut reader).map_err(|e| e.to_string())
}

pub(crate) fn get_query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        if parts.next() == Some(key) {
            return parts.next();
        }
    }
    None
}

/// Per-handler logging helper with Request ID correlation.
pub fn log_request(req: &Request<'_, '_, '_>, endpoint: &str) -> LogGuard {
    let req_id = generate_request_id();
    log::debug!(
        "[{}] incoming request: {} {} -> {}",
        req_id,
        req.method(),
        req.path(),
        endpoint
    );
    LogGuard {
        req_id,
        method: req.method().to_string(),
        path: req.path().to_string(),
        start: Instant::now(),
    }
}

pub struct LogGuard {
    pub req_id: String,
    method: String,
    path: String,
    start: Instant,
}

impl Drop for LogGuard {
    fn drop(&mut self) {
        let duration = self.start.elapsed();
        log::info!(
            "[{}] completed: {} {} in {:?}",
            self.req_id,
            self.method,
            self.path,
            duration
        );
    }
}

pub mod users;

use crate::models::{
    ApiErrorResponse, ErrorDetails, HealthCheck, SearchResults, TimestampResponse,
};

pub fn index_handler(_req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&_req, "index");
    rsp.status_code(200, "OK");
    rsp.header("Content-Type: text/plain");
    rsp.body("Welcome to may_minihttp!");
    Ok(())
}

pub fn health_handler(_req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&_req, "health");
    let health = HealthCheck {
        status: "ok".to_string(),
    };
    send_json(rsp, 200, "OK", &health)?;
    Ok(())
}

pub fn search_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "search");
    let query = req.path().split('?').nth(1).unwrap_or("");

    let q = get_query_param(query, "q").unwrap_or("");
    let limit = get_query_param(query, "limit").unwrap_or("10");

    let results = SearchResults {
        results: Vec::new(),
        query: q.to_string(),
        limit: limit.to_string(),
    };
    send_json(rsp, 200, "OK", &results)?;
    Ok(())
}

pub fn not_found(_req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    send_error(
        rsp,
        404,
        "Not Found",
        "resource_not_found",
        "The requested resource was not found.",
        None,
    )
}

/// GET /api/timestamp — returns current Unix timestamp.
///
/// This handler demonstrates **per-handler middleware** (Layer 3):
/// uses `log_request()` + `LogGuard` for endpoint-specific logging
/// with automatic timing, separate from the global middleware.
pub fn timestamp_handler(_req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&_req, "timestamp");

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| io::Error::other(e.to_string()))?;

    let ts = TimestampResponse {
        timestamp: now.as_millis(),
        formatted: now.as_secs().to_string(),
    };
    send_json(rsp, 200, "OK", &ts)?;
    Ok(())
}

pub fn options_preflight_handler(
    _req: Request<'_, '_, '_>,
    rsp: &mut Response<'_>,
) -> HandlerResult {
    rsp.status_code(204, "No Content");
    add_default_headers(rsp);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_query_param_found() {
        let query = "q=hello&limit=10";
        assert_eq!(get_query_param(query, "q"), Some("hello"));
        assert_eq!(get_query_param(query, "limit"), Some("10"));
    }

    #[test]
    fn test_get_query_param_not_found() {
        let query = "q=hello&limit=10";
        assert_eq!(get_query_param(query, "offset"), None);
    }

    #[test]
    fn test_get_query_param_empty_query() {
        assert_eq!(get_query_param("", "q"), None);
    }

    #[test]
    fn test_get_query_param_duplicate_keys_returns_first() {
        let query = "q=first&q=second";
        assert_eq!(get_query_param(query, "q"), Some("first"));
    }

    #[test]
    fn test_get_query_param_value_with_equals_sign() {
        let query = "expr=a=b";
        // splitn(2, '=') means only the first '=' splits
        assert_eq!(get_query_param(query, "expr"), Some("a=b"));
    }

    #[test]
    fn test_generate_request_id_format() {
        let id1 = generate_request_id();
        let id2 = generate_request_id();
        assert!(id1.starts_with("req_"));
        // monotonic counter ensures uniqueness
        assert_ne!(id1, id2);
    }
}
