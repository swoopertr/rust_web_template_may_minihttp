use std::net::SocketAddr;

use crate::db::DatabaseConfig;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub bind_addr: SocketAddr,
    pub grpc_bind_addr: SocketAddr,
    pub database: DatabaseConfig,
}

impl ServerConfig {
    pub fn load() -> Self {
        let bind_addr = std::env::var("BIND_ADDR")
            .ok()
            .unwrap_or_else(|| "127.0.0.1:8080".to_string())
            .parse::<SocketAddr>()
            .expect("invalid BIND_ADDR");

        let grpc_bind_addr = std::env::var("GRPC_BIND_ADDR")
            .ok()
            .unwrap_or_else(|| "127.0.0.1:50051".to_string())
            .parse::<SocketAddr>()
            .expect("invalid GRPC_BIND_ADDR");

        Self {
            bind_addr,
            grpc_bind_addr,
            database: DatabaseConfig::load(),
        }
    }
}