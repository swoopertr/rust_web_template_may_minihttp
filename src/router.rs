use may_minihttp::{Request, Response};
use std::collections::HashMap;
use std::io;

pub type HandlerFn = fn(Request<'_, '_, '_>, &mut Response<'_>) -> io::Result<()>;

#[derive(Clone, Default)]
pub struct Router {
    exact: HashMap<(String, String), HandlerFn>,
    prefix: Vec<(String, String, HandlerFn)>,
    fallback: Option<HandlerFn>,
}

impl Router {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn route(mut self, method: &str, path: &str, handler: HandlerFn) -> Self {
        self.exact
            .insert((method.to_string(), path.to_string()), handler);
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
