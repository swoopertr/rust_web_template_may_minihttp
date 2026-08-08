use may_minihttp::{HttpService, Request, Response};
use std::io;
use std::time::Instant;

use crate::router::Router;

#[derive(Clone)]
pub struct AppHandler {
    router: Router,
    log_global: bool,
}

impl AppHandler {
    pub fn new(router: Router) -> Self {
        Self {
            router,
            log_global: true,
        }
    }

    pub fn with_global_logging(mut self, enabled: bool) -> Self {
        self.log_global = enabled;
        self
    }

    pub fn handle(
        &self,
        req: Request<'_, '_, '_>,
        rsp: &mut Response<'_>,
    ) -> io::Result<()> {
        self.router.handle(req, rsp)
    }
}

impl HttpService for AppHandler {
    fn call(
        &mut self,
        req: Request<'_, '_, '_>,
        rsp: &mut Response<'_>,
    ) -> io::Result<()> {
        let method = req.method().to_string();
        let path = req.path().to_string();

        if self.log_global {
            log::info!("[global] {} {} -> matched", method, path);
        }
        let start = Instant::now();

        let result = self.router.handle(req, rsp);

        if self.log_global {
            let elapsed = start.elapsed();
            match &result {
                Ok(()) => log::info!(
                    "[global] {} {} completed in {:?}",
                    method,
                    path,
                    elapsed,
                ),
                Err(e) => log::error!(
                    "[global] {} {} failed in {:?}: {}",
                    method,
                    path,
                    elapsed,
                    e
                ),
            }
        }

        result
    }
}
