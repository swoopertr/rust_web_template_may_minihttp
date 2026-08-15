//! Gateway gRPC client hub.
//!
//! The HTTP edge runs on the `may` coroutine runtime (`may_minihttp`), while
//! `tonic` gRPC is built on `tokio`. Those runtimes do not share an executor, so
//! [`GrpcClientHub`] owns a private multi-thread tokio runtime that lets
//! synchronous may handlers drive outbound gRPC calls through
//! [`tokio::runtime::Runtime::block_on`].
//!
//! The upstream channel is created lazily (tonic reconnects automatically), so
//! the edge starts even when upstream microservices are not yet available —
//! individual RPC failures surface to the caller rather than at boot.

// `tonic::Status` is large (it carries metadata + a `Bytes` buffer) and is the
// canonical error type returned by generated tonic clients. Returning it by
// value here is the idiomatic tonic pattern, so silence the lint for the module.
#![allow(clippy::result_large_err)]

use std::sync::OnceLock;
use std::time::Duration;

use tonic::transport::{Channel, Endpoint};
use tonic::{Code, Request, Status};

use crate::grpc::proto::{
    internal_service_client::InternalServiceClient, user_service_client::UserServiceClient,
    CreateUserRequest, DeleteUserRequest, GetTimestampRequest, GetUserRequest, HealthCheckRequest,
    ListUsersRequest, UpdateUserRequest,
};
use crate::models::User;

/// Owns the tokio runtime + upstream channel for forwarding to the inner
/// `UserService`/`InternalService` microservices.
///
/// A single instance is installed process-wide via [`init`] and accessed through
/// [`get`]; this mirrors the `get_user_db()` pattern used elsewhere in the crate.
#[derive(Debug)]
pub struct GrpcClientHub {
    rt: tokio::runtime::Runtime,
    channel: Channel,
    target: String,
}

impl GrpcClientHub {
    /// Build a hub targeting the given gRPC address, e.g. `http://127.0.0.1:50051`.
    ///
    /// The connection is established **lazily** (via `connect_lazy`), so this
    /// succeeds even when the upstream microservice is not yet reachable and the
    /// channel will keep retrying until it is.
    pub fn connect(addr: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?;

        // `Endpoint::connect_lazy` registers a background connection worker via
        // `tokio::spawn`, which requires an active tokio runtime context. We are
        // constructing the hub from a non-tokio context (a may coroutine), so the
        // spawn must happen on the hub's own runtime.
        let channel = rt.block_on(async {
            let endpoint = Endpoint::from_shared(addr.to_string())?;
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(endpoint.connect_lazy())
        })?;

        Ok(Self {
            rt,
            channel,
            target: addr.to_string(),
        })
    }

    pub fn target(&self) -> &str {
        &self.target
    }

    /// Drives an async gRPC call on this hub's tokio runtime and returns its
    /// result. Safe to call from a may coroutine (which is not itself on a
    /// tokio runtime).
    fn call<T, F>(&self, fut: F) -> Result<T, Status>
    where
        F: std::future::Future<Output = Result<T, Status>> + Send + 'static,
        T: Send + 'static,
    {
        self.rt.block_on(fut)
    }

    // ---- UserService (outbound, proxied by the HTTP edge) ----

    pub fn list_users(&self, limit: usize, offset: usize) -> Result<Vec<User>, Status> {
        let mut client = UserServiceClient::new(self.channel.clone());
        let req = ListUsersRequest {
            limit: limit as u32,
            offset: offset as u32,
        };
        self.call(async move {
            let resp = client.list_users(Request::new(req)).await?;
            Ok(resp
                .into_inner()
                .users
                .into_iter()
                .map(|u| User {
                    id: u.id,
                    name: u.name,
                })
                .collect())
        })
    }

    pub fn get_user(&self, id: &str) -> Result<Option<User>, Status> {
        let mut client = UserServiceClient::new(self.channel.clone());
        let id = id.to_string();
        self.call(async move {
            let resp = client.get_user(Request::new(GetUserRequest { id })).await?;
            Ok(resp.into_inner().user.map(|u| User {
                id: u.id,
                name: u.name,
            }))
        })
    }

    pub fn create_user(&self, name: &str) -> Result<User, Status> {
        let mut client = UserServiceClient::new(self.channel.clone());
        let name = name.to_string();
        self.call(async move {
            let resp = client
                .create_user(Request::new(CreateUserRequest { name }))
                .await?;
            let u = resp
                .into_inner()
                .user
                .ok_or_else(|| Status::internal("create_user returned no user"))?;
            Ok(User {
                id: u.id,
                name: u.name,
            })
        })
    }

    pub fn update_user(&self, id: &str, name: Option<&str>) -> Result<Option<User>, Status> {
        let mut client = UserServiceClient::new(self.channel.clone());
        let id = id.to_string();
        let name = name.map(|n| n.to_string());
        self.call(async move {
            let resp = client
                .update_user(Request::new(UpdateUserRequest { id, name }))
                .await?;
            Ok(resp.into_inner().user.map(|u| User {
                id: u.id,
                name: u.name,
            }))
        })
    }

    pub fn delete_user(&self, id: &str) -> Result<bool, Status> {
        let mut client = UserServiceClient::new(self.channel.clone());
        let id = id.to_string();
        self.call(async move {
            let resp = client
                .delete_user(Request::new(DeleteUserRequest { id }))
                .await?;
            Ok(resp.into_inner().deleted)
        })
    }

    // ---- InternalService (peer health / time) ----

    pub fn health_check(&self) -> Result<bool, Status> {
        let mut client = InternalServiceClient::new(self.channel.clone());
        self.call(async move {
            let resp = client
                .health_check(Request::new(HealthCheckRequest {}))
                .await?;
            Ok(resp.into_inner().ok)
        })
    }

    pub fn get_timestamp(&self) -> Result<Duration, Status> {
        let mut client = InternalServiceClient::new(self.channel.clone());
        self.call(async move {
            let resp = client
                .get_timestamp(Request::new(GetTimestampRequest {}))
                .await?;
            let i = resp.into_inner();
            Ok(Duration::new(i.unix_seconds as u64, i.unix_nanos as u32))
        })
    }
}

static HUB: OnceLock<GrpcClientHub> = OnceLock::new();

/// Install the process-wide gRPC client hub pointing at `addr`.
///
/// Must be called exactly once at startup (typically in `main`) before any
/// handler forwards a request upstream.
pub fn init(addr: &str) -> Result<(), String> {
    let hub = GrpcClientHub::connect(addr)
        .map_err(|e| format!("failed to initialize gRPC client hub: {e}"))?;
    HUB.set(hub)
        .map_err(|_| "gRPC client hub already initialized".to_string())?;
    log::info!("gRPC client hub initialized -> forwarding to {}", addr);
    Ok(())
}

/// Returns the process-wide gRPC client hub.
///
/// Panics if [`init`] has not been called.
pub fn get() -> &'static GrpcClientHub {
    HUB.get()
        .expect("gRPC client hub not initialized; call crate::grpc::hub::init() at startup")
}

/// Maps a tonic [`Status`] (returned by an upstream RPC) into an HTTP response
/// via [`super::send_error`], so gateway handlers can surface upstream failures
/// with sensible status codes.
pub(crate) fn status_to_http_code(status: &Status) -> (usize, &'static str) {
    match status.code() {
        Code::NotFound => (404, "Not Found"),
        Code::InvalidArgument => (400, "Bad Request"),
        Code::AlreadyExists => (409, "Conflict"),
        Code::PermissionDenied => (403, "Forbidden"),
        Code::Unauthenticated => (401, "Unauthorized"),
        _ => (502, "Bad Gateway"),
    }
}
