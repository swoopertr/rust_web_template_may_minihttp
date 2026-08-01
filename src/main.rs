use rust_web_template_may_minihttp::config::ServerConfig;
use rust_web_template_may_minihttp::handler::AppHandler;
use rust_web_template_may_minihttp::router::Router;

use may_minihttp::HttpServerWithHeaders;
use std::io;

fn main() -> io::Result<()> {
    env_logger::init();

    let config = ServerConfig::load();
    let router = Router::new();
    let handler = AppHandler::new(router);

    let server = HttpServerWithHeaders::<_, 64>(handler);
    log::info!("Starting server on {}", config.bind_addr);
    let handle = server.start(config.bind_addr)?;

    handle.join().unwrap();
    Ok(())
}