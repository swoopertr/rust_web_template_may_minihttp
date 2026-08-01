use std::net::SocketAddr;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub bind_addr: SocketAddr,
}

impl ServerConfig {
    pub fn load() -> Self {
        Self {
            bind_addr: "127.0.0.1:8080".parse().expect("invalid bind address"),
        }
    }
}