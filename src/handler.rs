use may_minihttp::{HttpService, Request, Response};
use std::io;

use crate::router::Router;

#[derive(Clone)]
pub struct AppHandler {
    router: Router,
}

impl AppHandler {
    pub fn new(router: Router) -> Self {
        Self { router }
    }
}

impl HttpService for AppHandler {
    fn call(
        &mut self,
        req: Request<'_, '_, '_>,
        rsp: &mut Response<'_>,
    ) -> io::Result<()> {
        // Global logging middleware
        //let method = req.method().to_string();
        //let path = req.path().to_string();
        //let start = Instant::now();

        //log::info!("[global] {} {} -> matched", method, path);

        let result = self.router.handle(req, rsp);
        //let elapsed = start.elapsed();

        // match &result {
        //     Ok(()) => log::info!("[global] {} {} completed in {:?}", method, path, elapsed),
        //     Err(e) => log::error!("[global] {} {} failed in {:?}: {}", method, path, elapsed, e),
        // }

        result
    }
}
