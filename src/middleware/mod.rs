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

    /// Update verbosity from a `LogConfig` (overrides the level).
    pub fn from_config(mut self, config: &LogConfig) -> Logger {
        self.level = config.level;
        self
    }
}

/// Configuration for the `Logger` middleware, typically sourced from
/// environment variables so that log verbosity can be tuned without
/// recompiling.
///
/// # Environment variables
///
/// | Variable       | Description                                   | Default |
/// |----------------|-----------------------------------------------|---------|
/// | `LOG_LEVEL`    | `debug` \| `info` \| `warn`                   | `info`  |
/// | `LOG_NAME`     | A label prepended to log lines                | `log`   |
///
/// # Example
///
/// ```bash
/// # Verbose debug logging with a custom label
/// LOG_LEVEL=debug LOG_NAME=api cargo run
/// ```
#[derive(Debug, Clone)]
pub struct LogConfig {
    pub level: LogLevel,
    pub name: String,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: LogLevel::Info,
            name: "log".to_string(),
        }
    }
}

impl LogConfig {
    /// Build a `LogConfig` from environment variables (`LOG_LEVEL`, `LOG_NAME`).
    pub fn from_env() -> Self {
        let level = std::env::var("LOG_LEVEL")
            .ok()
            .as_deref()
            .unwrap_or("info")
            .parse()
            .unwrap_or(LogLevel::Info);

        let name = std::env::var("LOG_NAME").unwrap_or_else(|_| "log".to_string());

        Self { level, name }
    }
}

impl std::str::FromStr for LogLevel {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "debug" => Ok(LogLevel::Debug),
            "info" => Ok(LogLevel::Info),
            "warn" | "warning" => Ok(LogLevel::Warn),
            _ => Err(()),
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

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Simple thread-safe rate limiter middleware component.
#[derive(Debug, Clone)]
pub struct RateLimiter {
    max_requests: usize,
    counter: Arc<AtomicUsize>,
}

impl RateLimiter {
    pub fn new(max_requests: usize) -> Self {
        Self {
            max_requests,
            counter: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn check_limit(&self) -> bool {
        let count = self.counter.fetch_add(1, Ordering::Relaxed);
        count < self.max_requests
    }

    pub fn reset(&self) {
        self.counter.store(0, Ordering::Relaxed);
    }

    pub fn remaining(&self) -> usize {
        let current = self.counter.load(Ordering::Relaxed);
        if current >= self.max_requests {
            0
        } else {
            self.max_requests - current
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_level_from_str() {
        use std::str::FromStr;
        assert_eq!(LogLevel::from_str("debug").unwrap(), LogLevel::Debug);
        assert_eq!(LogLevel::from_str("INFO").unwrap(), LogLevel::Info);
        assert_eq!(LogLevel::from_str("warn").unwrap(), LogLevel::Warn);
        assert_eq!(LogLevel::from_str("warning").unwrap(), LogLevel::Warn);
        assert!(LogLevel::from_str("verbose").is_err());
    }

    #[test]
    fn test_logger_default_level() {
        let logger = Logger::new("test");
        assert_eq!(logger.level, LogLevel::Info);
    }

    #[test]
    fn test_logger_with_level() {
        let logger = Logger::new("test").with_level(LogLevel::Debug);
        assert_eq!(logger.level, LogLevel::Debug);
    }

    #[test]
    fn test_log_config_default() {
        let cfg = LogConfig::default();
        assert_eq!(cfg.level, LogLevel::Info);
        assert_eq!(cfg.name, "log");
    }

    #[test]
    fn test_log_config_from_config() {
        let cfg = LogConfig {
            level: LogLevel::Debug,
            name: "custom".to_string(),
        };
        let logger = Logger::new("original").from_config(&cfg);
        assert_eq!(logger.level, LogLevel::Debug);
    }

    #[test]
    fn test_log_config_from_env() {
        // Defaults: env vars absent.
        std::env::remove_var("LOG_LEVEL");
        std::env::remove_var("LOG_NAME");
        let cfg = LogConfig::from_env();
        assert_eq!(cfg.level, LogLevel::Info);
        assert_eq!(cfg.name, "log");

        // Custom: env vars present.
        std::env::set_var("LOG_LEVEL", "debug");
        std::env::set_var("LOG_NAME", "myapi");
        let cfg = LogConfig::from_env();
        assert_eq!(cfg.level, LogLevel::Debug);
        assert_eq!(cfg.name, "myapi");

        // Restore so parallel tests stay deterministic.
        std::env::remove_var("LOG_LEVEL");
        std::env::remove_var("LOG_NAME");
    }

    #[test]
    fn test_rate_limiter_allows_under_limit() {
        let limiter = RateLimiter::new(5);
        for _ in 0..5 {
            assert!(limiter.check_limit());
        }
    }

    #[test]
    fn test_rate_limiter_blocks_over_limit() {
        let limiter = RateLimiter::new(2);
        assert!(limiter.check_limit());
        assert!(limiter.check_limit());
        assert!(!limiter.check_limit());
        assert!(!limiter.check_limit());
    }

    #[test]
    fn test_rate_limiter_remaining() {
        let limiter = RateLimiter::new(5);
        assert_eq!(limiter.remaining(), 5);
        limiter.check_limit();
        assert_eq!(limiter.remaining(), 4);
    }

    #[test]
    fn test_rate_limiter_reset() {
        let limiter = RateLimiter::new(3);
        limiter.check_limit();
        limiter.check_limit();
        assert_eq!(limiter.remaining(), 1);
        limiter.reset();
        assert_eq!(limiter.remaining(), 3);
    }
}
