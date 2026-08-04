use rust_web_template_may_minihttp::config::ServerConfig;
use rust_web_template_may_minihttp::handler::AppHandler;
use rust_web_template_may_minihttp::handlers::users::{user_detail_handler, users_handler};
use rust_web_template_may_minihttp::handlers::{
    health_handler, index_handler, not_found, search_handler, timestamp_handler,
};
use rust_web_template_may_minihttp::router::Router;

use may_minihttp::HttpServerWithHeaders;
use std::io;

fn main() -> io::Result<()> {
    env_logger::init();

    let config = ServerConfig::load();
    let router = Router::new()
        .route("GET", "/", index_handler)
        .route("GET", "/health", health_handler)
        .route("GET", "/api/users", users_handler)
        .route_prefix("GET", "/api/users/", user_detail_handler)
        .route_prefix("GET", "/api/search", search_handler)
        .route("GET", "/api/timestamp", timestamp_handler)
        .fallback(not_found);
    let handler = AppHandler::new(router);

    let server = HttpServerWithHeaders::<_, 64>(handler);
    log::info!("Starting server on {}", config.bind_addr);
    let handle = server.start(config.bind_addr)?;

    handle.join().unwrap();
    Ok(())
}