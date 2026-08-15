use std::net::SocketAddr;

/// Edge (gateway) configuration.
///
/// This process is the public HTTP edge: it receives traffic from a load
/// balancer and proxies to upstream microservices over gRPC. It does not hold
/// domain data itself — user records live in a separate `UserService` inner
/// microservice reachable at [`ServerConfig::user_service_addr`].
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Public HTTP bind address (frontend for the load balancer).
    pub bind_addr: SocketAddr,
    /// Upstream gRPC target of the inner `UserService` microservice the edge
    /// forwards user requests to, e.g. `http://127.0.0.1:50051`.
    pub user_service_addr: String,
}

impl ServerConfig {
    pub fn load() -> Self {
        let bind_addr = std::env::var("BIND_ADDR")
            .ok()
            .unwrap_or_else(|| "127.0.0.1:8080".to_string())
            .parse::<SocketAddr>()
            .expect("invalid BIND_ADDR");

        let user_service_addr = std::env::var("USER_SERVICE_ADDR")
            .ok()
            .unwrap_or_else(|| "http://127.0.0.1:50051".to_string());

        Self {
            bind_addr,
            user_service_addr,
        }
    }
}
