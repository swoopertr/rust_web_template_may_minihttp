//! gRPC / service-to-service communication layer (client side).
//!
//! This process is the public HTTP edge. It forwards inbound requests to
//! upstream inner microservices over gRPC using the generated tonic clients.
//! The gRPC **server** implementations live in a separate microservice project;
//! this crate only ships the protobuf contract ([`proto`]) and the reusable
//! [`client`] wrappers plus the [`hub`] runtime bridge that lets synchronous
//! `may_minihttp` handlers drive outbound `tonic` (tokio) gRPC calls.

pub mod hub;
pub mod proto;
