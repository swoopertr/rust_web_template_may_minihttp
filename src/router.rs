use may_minihttp::{Request, Response};
use std::io;

use crate::handlers::users::{user_detail_handler, users_handler};
use crate::handlers::{
    health_handler, index_handler, not_found, search_handler, timestamp_handler,
};

#[derive(Clone, Default)]
pub struct Router;

impl Router {
    pub fn new() -> Self {
        Self
    }

    pub fn handle(
        &self,
        req: Request<'_, '_, '_>,
        rsp: &mut Response<'_>,
    ) -> io::Result<()> {
        match req.method() {
            "GET" => {
                let path = req.path().split('?').next().unwrap_or("/");
                match path {
                    "/" => index_handler(req, rsp),
                    "/health" => health_handler(req, rsp),
                    "/api/users" => users_handler(req, rsp),
                    p if p.starts_with("/api/users/") => user_detail_handler(req, rsp),
                    p if p.starts_with("/api/search") => search_handler(req, rsp),
                    "/api/timestamp" => timestamp_handler(req, rsp),
                    _ => not_found(rsp),
                }
            }
            _ => not_found(rsp),
        }
    }
}
