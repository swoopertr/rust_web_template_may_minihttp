use may_minihttp::{Request, Response};
use std::io;
use std::time::Instant;

type HandlerResult = io::Result<()>;

pub(crate) fn add_default_headers(rsp: &mut Response<'_>) {
    rsp.header("Content-Type: application/json");
    rsp.header("T-k-p-100: 1");
}

pub(crate) fn send_json<T: serde::Serialize>(
    rsp: &mut Response<'_>,
    code: usize,
    msg: &'static str,
    data: &T,
) -> io::Result<()> {
    let json = serde_json::to_string(data).map_err(|e| {
        io::Error::other(format!("JSON serialize error: {}", e))
    })?;
    rsp.status_code(code, msg);
    add_default_headers(rsp);
    rsp.body_vec(json.into_bytes());
    Ok(())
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

/// Per-handler logging helper.
/// Can be called inside specific handlers for endpoint-specific logging.
///
/// # Example
/// ```ignore
/// pub fn my_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
///     let _guard = log_request(&req, "my_endpoint");
///     // ... handler logic ...
///     Ok(())
/// }
/// ```
pub fn log_request(req: &Request<'_, '_, '_>, endpoint: &str) -> LogGuard {
    log::debug!(
        "incoming request: {} {} -> {}",
        req.method(),
        req.path(),
        endpoint
    );
    LogGuard {
        method: req.method().to_string(),
        path: req.path().to_string(),
        start: Instant::now(),
    }
}

pub struct LogGuard {
    method: String,
    path: String,
    start: Instant,
}

impl Drop for LogGuard {
    fn drop(&mut self) {
        let duration = self.start.elapsed();
        log::info!(
            "completed: {} {} in {:?}",
            self.method,
            self.path,
            duration
        );
    }
}

pub mod users;

use crate::models::{HealthCheck, NotFound, SearchResults, TimestampResponse};

pub fn index_handler(_req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&_req, "index");
    rsp.status_code(200, "OK");
    rsp.header("Content-Type: text/plain");
    rsp.header("T-k-p-100: 1");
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
    let error = NotFound {
        error: "Not Found".to_string(),
    };
    send_json(rsp, 404, "Not Found", &error)?;
    Ok(())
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
