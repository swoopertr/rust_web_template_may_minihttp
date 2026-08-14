//! gRPC / service-to-service internal communication layer.
//!
//! Exposes the protobuf-generated contracts ([`proto`]) plus a reusable
//! [`service::UserServiceServer`] implementation and an [`client::UserManagementClient`]
//! for making outgoing gRPC calls to other services.
//!
//! Run the gRPC server (internal protocol) as its own process:
//!
//! ```sh
//! cargo run --bin grpc_server
//! ```
pub mod proto;
pub mod service;
pub mod client;
