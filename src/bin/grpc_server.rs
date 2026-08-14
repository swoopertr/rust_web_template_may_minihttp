use std::net::SocketAddr;

use rust_web_template_may_minihttp::config::ServerConfig;
use rust_web_template_may_minihttp::db::init_user_db;
use rust_web_template_may_minihttp::grpc::proto::{
    internal_service_server::InternalServiceServer, user_service_server::UserServiceServer,
};
use rust_web_template_may_minihttp::grpc::service::{InternalServiceImpl, UserServiceImpl};
use tonic::transport::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();

    let config = ServerConfig::load();
    init_user_db(&config.database)?;

    let addr: SocketAddr = config.grpc_bind_addr;

    let user_service = UserServiceServer::new(UserServiceImpl::new());
    let internal_service = InternalServiceServer::new(InternalServiceImpl::new());

    log::info!("gRPC (internal, service-to-service) server listening on {addr}");
    log::info!(
        "exposing UserService + InternalService (health/timestamp) for peer services"
    );

    Server::builder()
        .add_service(user_service)
        .add_service(internal_service)
        .serve(addr)
        .await?;

    Ok(())
}
