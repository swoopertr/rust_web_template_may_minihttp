use may_minihttp::{HttpService, Request, Response};
use std::io;
use std::time::{Duration, Instant};

/// Logger middleware — wraps an `HttpService` and logs requests with timing.
///
/// Can be applied globally (wrap the router) or per-endpoint
/// (wrap individual handlers).
///
/// # Example: Global middleware
/// ```ignore
/// use rust_web_template_may_minihttp::middleware::Logger;
/// let logger = Logger::new("global");
/// let service = logger.wrap(router);
/// ```
///
/// # Example: Per-endpoint middleware
/// ```ignore
/// let logger = Logger::new("users");
/// let wrapped_handler = logger.wrap(|| user_detail_handler);
/// ```
#[derive(Debug, Clone)]
pub struct Logger {
    name: String,
    level: LogLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
}

impl Default for Logger {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            level: LogLevel::Info,
        }
    }
}

impl Logger {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            level: LogLevel::Info,
        }
    }

    pub fn with_level(mut self, level: LogLevel) -> Self {
        self.level = level;
        self
    }

    /// Wrap an `HttpService` with logging middleware.
    pub fn wrap<S: HttpService>(self, inner: S) -> LoggedService<S> {
        LoggedService {
            name: self.name,
            level: self.level,
            inner,
        }
    }
}

/// A service wrapped with logging.
pub struct LoggedService<S> {
    name: String,
    level: LogLevel,
    inner: S,
}

impl<S: HttpService> HttpService for LoggedService<S> {
    fn call(
        &mut self,
        req: Request<'_, '_, '_>,
        rsp: &mut Response<'_>,
    ) -> io::Result<()> {
        let method = req.method().to_string();
        let path = req.path().to_string();
        let start = Instant::now();

        self.log_incoming(&method, &path);

        let result = self.inner.call(req, rsp);
        let elapsed = start.elapsed();

        self.log_completed(&method, &path, &result, elapsed);
        result
    }
}

impl<S> LoggedService<S> {
    fn log_incoming(&self, method: &str, path: &str) {
        let msg = format!("[{}] {} {} -> matched", self.name, method, path);
        match self.level {
            LogLevel::Debug => log::debug!("{}", msg),
            LogLevel::Info => log::info!("{}", msg),
            LogLevel::Warn => log::warn!("{}", msg),
        }
    }

    fn log_completed(&self, method: &str, path: &str, result: &io::Result<()>, duration: Duration) {
        match result {
            Ok(()) => {
                let msg = format!(
                    "[{}] {} {} completed in {:?}",
                    self.name, method, path, duration
                );
                match self.level {
                    LogLevel::Debug => log::debug!("{}", msg),
                    LogLevel::Info => log::info!("{}", msg),
                    LogLevel::Warn => log::warn!("{}", msg),
                }
            }
            Err(e) => {
                log::error!(
                    "[{}] {} {} failed in {:?}: {}",
                    self.name,
                    method,
                    path,
                    duration,
                    e
                );
            }
        }
    }
}
