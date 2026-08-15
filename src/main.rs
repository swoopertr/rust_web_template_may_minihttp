use rust_web_template_may_minihttp::config::ServerConfig;
use rust_web_template_may_minihttp::grpc::hub;
use rust_web_template_may_minihttp::handler::AppHandler;
use rust_web_template_may_minihttp::handlers::users::{
    create_user_handler, delete_user_handler, update_user_handler, user_detail_handler,
    users_handler,
};
use rust_web_template_may_minihttp::handlers::{
    health_handler, index_handler, not_found, options_preflight_handler, search_handler,
    timestamp_handler,
};
use rust_web_template_may_minihttp::router::Router;

use may_minihttp::HttpServerWithHeaders;
use std::io;

fn main() -> io::Result<()> {
    env_logger::init();

    let config = ServerConfig::load();

    // This process is the public HTTP edge: it forwards user requests to the
    // inner `UserService` gRPC microservice. The channel connects lazily (tonic
    // reconnects), so the edge boots even if the upstream is started later.
    hub::init(&config.user_service_addr).map_err(io::Error::other)?;

    // Enable global logging unless LOG_GLOBAL=0 is set.
    let log_global = std::env::var("LOG_GLOBAL")
        .map(|v| v != "0")
        .unwrap_or(true);

    let router = Router::new()
        .route("GET", "/", index_handler)
        .route("GET", "/health", health_handler)
        .route_prefix("OPTIONS", "/", options_preflight_handler)
        .route("GET", "/api/v1/users", users_handler)
        .route("POST", "/api/v1/users", create_user_handler)
        .route("GET", "/api/v1/users/:id", user_detail_handler)
        .route("PUT", "/api/v1/users/:id", update_user_handler)
        .route("DELETE", "/api/v1/users/:id", delete_user_handler)
        .route("GET", "/api/v1/search", search_handler)
        .route("GET", "/api/v1/timestamp", timestamp_handler)
        .fallback(not_found);

    let handler = AppHandler::new(router).with_global_logging(log_global);

    // Layer 2 (alternative): instead of AppHandler's built-in logging, you can
    // wrap the handler with the reusable Logger middleware.  This is useful
    // when you want a single logging boundary and don't need per-layer
    // granularity.  Note: using both Layer 1 and Layer 2 simultaneously would
    // double-log each request.
    //
    //   let log_cfg = LogConfig::from_env();
    //   let logger = Logger::new("layer2").from_config(&log_cfg);
    //   let handler = logger.wrap(handler);

    let server = HttpServerWithHeaders::<_, 64>(handler);
    log::info!("Starting server on {}", config.bind_addr);
    let handle = server.start(config.bind_addr)?;

    handle.join().unwrap();
    Ok(())
}
