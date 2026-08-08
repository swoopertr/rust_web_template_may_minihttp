use may_minihttp::{Request, Response};
use std::collections::HashMap;
use std::io;

pub type HandlerFn = fn(Request<'_, '_, '_>, &mut Response<'_>) -> io::Result<()>;

#[derive(Clone, Debug, PartialEq)]
enum Segment {
    Static(String),
    Param(String),
}

#[derive(Clone)]
struct RoutePattern {
    method: String,
    segments: Vec<Segment>,
    handler: HandlerFn,
}

#[derive(Clone, Default)]
pub struct Router {
    exact: HashMap<(String, String), HandlerFn>,
    patterns: Vec<RoutePattern>,
    prefix: Vec<(String, String, HandlerFn)>,
    fallback: Option<HandlerFn>,
}

impl Router {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn route(mut self, method: &str, path: &str, handler: HandlerFn) -> Self {
        if path.contains(':') || path.contains('{') {
            let segments = parse_segments(path);
            self.patterns.push(RoutePattern {
                method: method.to_string(),
                segments,
                handler,
            });
        } else {
            self.exact
                .insert((method.to_string(), path.to_string()), handler);
        }
        self
    }

    pub fn route_prefix(mut self, method: &str, prefix: &str, handler: HandlerFn) -> Self {
        self.prefix
            .push((method.to_string(), prefix.to_string(), handler));
        self
    }

    pub fn fallback(mut self, handler: HandlerFn) -> Self {
        self.fallback = Some(handler);
        self
    }

    pub fn handle(
        &self,
        req: Request<'_, '_, '_>,
        rsp: &mut Response<'_>,
    ) -> io::Result<()> {
        let method = req.method();
        let path = req.path().split('?').next().unwrap_or("/");

        if let Some(handler) = self.exact.get(&(method.to_string(), path.to_string())) {
            return handler(req, rsp);
        }

        let req_segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();

        for pattern in &self.patterns {
            if pattern.method == method && match_segments(&pattern.segments, &req_segments) {
                return (pattern.handler)(req, rsp);
            }
        }

        for (route_method, prefix, handler) in &self.prefix {
            if route_method == method && path.starts_with(prefix) {
                return handler(req, rsp);
            }
        }

        match self.fallback {
            Some(handler) => handler(req, rsp),
            None => {
                rsp.status_code(404, "Not Found");
                rsp.header("Content-Type: text/plain");
                rsp.body("Not Found");
                Ok(())
            }
        }
    }
}

fn parse_segments(path: &str) -> Vec<Segment> {
    path.split('/')
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.starts_with(':') {
                Segment::Param(s[1..].to_string())
            } else if s.starts_with('{') && s.ends_with('}') {
                Segment::Param(s[1..s.len() - 1].to_string())
            } else {
                Segment::Static(s.to_string())
            }
        })
        .collect()
}

fn match_segments(pattern_segments: &[Segment], req_segments: &[&str]) -> bool {
    if pattern_segments.len() != req_segments.len() {
        return false;
    }
    for (pat, req_seg) in pattern_segments.iter().zip(req_segments.iter()) {
        match pat {
            Segment::Static(s) => {
                if s != req_seg {
                    return false;
                }
            }
            Segment::Param(_) => {
                if req_seg.is_empty() {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn echo_handler(_req: Request<'_, '_, '_>, _rsp: &mut Response<'_>) -> io::Result<()> {
        Ok(())
    }

    #[test]
    fn test_parse_static_segments() {
        let segs = parse_segments("/api/v1/users");
        assert_eq!(
            segs,
            vec![
                Segment::Static("api".into()),
                Segment::Static("v1".into()),
                Segment::Static("users".into()),
            ]
        );
    }

    #[test]
    fn test_parse_param_segments() {
        let segs = parse_segments("/api/v1/users/:id");
        assert_eq!(
            segs,
            vec![
                Segment::Static("api".into()),
                Segment::Static("v1".into()),
                Segment::Static("users".into()),
                Segment::Param("id".into()),
            ]
        );
    }

    #[test]
    fn test_parse_braced_param_segments() {
        let segs = parse_segments("/api/v1/users/{id}");
        assert_eq!(
            segs,
            vec![
                Segment::Static("api".into()),
                Segment::Static("v1".into()),
                Segment::Static("users".into()),
                Segment::Param("id".into()),
            ]
        );
    }

    #[test]
    fn test_match_exact_segments() {
        let pattern = parse_segments("/api/users");
        let request: Vec<&str> = vec!["api", "users"];
        assert!(match_segments(&pattern, &request));
    }

    #[test]
    fn test_match_param_segment() {
        let pattern = parse_segments("/api/users/:id");
        let request: Vec<&str> = vec!["api", "users", "42"];
        assert!(match_segments(&pattern, &request));
    }

    #[test]
    fn test_no_match_param_vs_static() {
        let pattern = parse_segments("/api/users");
        let request: Vec<&str> = vec!["api", "users", "42"];
        assert!(!match_segments(&pattern, &request));
    }

    #[test]
    fn test_no_match_wrong_static() {
        let pattern = parse_segments("/api/posts");
        let request: Vec<&str> = vec!["api", "users", "42"];
        assert!(!match_segments(&pattern, &request));
    }

    #[test]
    fn test_no_match_empty_param() {
        let pattern = parse_segments("/api/users/:id");
        let request: Vec<&str> = vec!["api", "users", ""];
        assert!(!match_segments(&pattern, &request));
    }

    #[test]
    fn test_router_builder_exact_route() {
        let router = Router::new().route("GET", "/health", echo_handler);
        assert!(router
            .exact
            .contains_key(&("GET".to_string(), "/health".to_string())));
    }

    #[test]
    fn test_router_builder_param_route() {
        let router = Router::new().route("GET", "/api/users/:id", echo_handler);
        assert_eq!(router.patterns.len(), 1);
        assert!(!router
            .exact
            .contains_key(&("GET".to_string(), "/api/users/:id".to_string())));
    }

    #[test]
    fn test_router_builder_prefix_route() {
        let router = Router::new().route_prefix("OPTIONS", "/", echo_handler);
        assert_eq!(router.prefix.len(), 1);
    }

    #[test]
    fn test_router_fallback() {
        let router = Router::new().fallback(echo_handler);
        assert!(router.fallback.is_some());
    }

    #[test]
    fn test_router_no_fallback() {
        let router = Router::new();
        assert!(router.fallback.is_none());
    }
}

