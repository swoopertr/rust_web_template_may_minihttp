//! Integration tests for the edge's gRPC **client** hub.
//!
//! This crate is the HTTP edge / gateway: it ships only the gRPC *client*
//! (outgoing calls to inner microservices). The gRPC **server** lives in a
//! separate inner-microservice project. These tests therefore stand up a
//! minimal in-process `tonic` server — backed by the shared in-memory
//! [`UserDb`] — purely to exercise the [`GrpcClientHub`] synchronous forwarding
//! facade. The server is test-only; it is not part of this crate's binary.

use std::time::Duration;

use tokio::sync::oneshot;
use tonic::transport::Server;
use tonic::{Request, Response, Status};

use rust_web_template_may_minihttp::db::{UserDb, UserRepository};
use rust_web_template_may_minihttp::grpc::hub::GrpcClientHub;
use rust_web_template_may_minihttp::grpc::proto::internal_service_server::InternalService;
use rust_web_template_may_minihttp::grpc::proto::user_service_server::UserService;
use rust_web_template_may_minihttp::grpc::proto::{
    internal_service_server::InternalServiceServer, user_service_server::UserServiceServer,
    CreateUserRequest, CreateUserResponse, DeleteUserRequest, DeleteUserResponse,
    GetTimestampRequest, GetTimestampResponse, GetUserRequest, GetUserResponse, HealthCheckRequest,
    HealthCheckResponse, ListUsersRequest, ListUsersResponse, UpdateUserRequest,
    UpdateUserResponse, User as PbUser,
};
use rust_web_template_may_minihttp::models::User as ModelUser;

#[derive(Clone)]
struct TestUserService {
    db: UserDb,
}

impl TestUserService {
    fn new() -> Self {
        Self { db: UserDb::new() }
    }
    fn to_pb(u: &ModelUser) -> PbUser {
        PbUser {
            id: u.id.clone(),
            name: u.name.clone(),
        }
    }
}

#[tonic::async_trait]
impl UserService for TestUserService {
    async fn get_user(
        &self,
        request: Request<GetUserRequest>,
    ) -> Result<Response<GetUserResponse>, Status> {
        let id = request.into_inner().id;
        match self.db.get_user(&id) {
            Some(u) => Ok(Response::new(GetUserResponse {
                user: Some(Self::to_pb(&u)),
            })),
            None => Err(Status::not_found(format!("user {id} not found"))),
        }
    }

    async fn list_users(
        &self,
        request: Request<ListUsersRequest>,
    ) -> Result<Response<ListUsersResponse>, Status> {
        let r = request.into_inner();
        let users = self
            .db
            .list_users(r.limit as usize, r.offset as usize)
            .into_iter()
            .map(|u| Self::to_pb(&u))
            .collect();
        Ok(Response::new(ListUsersResponse {
            users,
            total: self.db.count_users() as u32,
        }))
    }

    async fn create_user(
        &self,
        request: Request<CreateUserRequest>,
    ) -> Result<Response<CreateUserResponse>, Status> {
        let name = request.into_inner().name;
        if name.trim().is_empty() {
            return Err(Status::invalid_argument("name must not be empty"));
        }
        let u = self.db.create_user(&name);
        Ok(Response::new(CreateUserResponse {
            user: Some(Self::to_pb(&u)),
        }))
    }

    async fn update_user(
        &self,
        request: Request<UpdateUserRequest>,
    ) -> Result<Response<UpdateUserResponse>, Status> {
        let inner = request.into_inner();
        if let Some(ref name) = inner.name {
            if name.trim().is_empty() {
                return Err(Status::invalid_argument("name must not be empty"));
            }
        }
        match self.db.update_user(&inner.id, inner.name.as_deref()) {
            Some(u) => Ok(Response::new(UpdateUserResponse {
                user: Some(Self::to_pb(&u)),
            })),
            None => Err(Status::not_found(format!("user {} not found", inner.id))),
        }
    }

    async fn delete_user(
        &self,
        request: Request<DeleteUserRequest>,
    ) -> Result<Response<DeleteUserResponse>, Status> {
        let id = request.into_inner().id;
        Ok(Response::new(DeleteUserResponse {
            deleted: self.db.delete_user(&id),
        }))
    }
}

#[derive(Clone, Default)]
struct TestInternalService;

#[tonic::async_trait]
impl InternalService for TestInternalService {
    async fn health_check(
        &self,
        _request: Request<HealthCheckRequest>,
    ) -> Result<Response<HealthCheckResponse>, Status> {
        Ok(Response::new(HealthCheckResponse {
            ok: true,
            status: "ok".to_string(),
        }))
    }

    async fn get_timestamp(
        &self,
        _request: Request<GetTimestampRequest>,
    ) -> Result<Response<GetTimestampResponse>, Status> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        Ok(Response::new(GetTimestampResponse {
            unix_seconds: now.as_secs() as i64,
            unix_nanos: now.subsec_nanos() as i64,
        }))
    }
}

/// Spawns an in-process tonic server on a random local port.
///
/// Returns the gRPC target URL and a shutdown sender. The server runs on its
/// own tokio runtime in a dedicated thread so the test (a plain blocking
/// `#[test]`) can drive the [`GrpcClientHub`] (which owns its own tokio
/// runtime) without nesting runtimes.
fn spawn_server() -> (String, oneshot::Sender<()>) {
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    // Reserve a random port in this (non-async) thread, then let the server
    // thread bind it via `serve_with_shutdown(addr, _)`.
    let probe = std::net::TcpListener::bind("127.0.0.1:0").expect("bind probe socket");
    let addr = probe.local_addr().unwrap();
    drop(probe);
    let target = format!("http://{addr}");

    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("build server runtime");
        rt.block_on(async move {
            let signal = async {
                let _ = shutdown_rx.await;
            };
            Server::builder()
                .add_service(UserServiceServer::new(TestUserService::new()))
                .add_service(InternalServiceServer::new(TestInternalService))
                .serve_with_shutdown(addr, signal)
                .await
                .expect("server loop");
        });
    });

    // Wait until the server thread has bound and is accepting connections.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        if std::net::TcpStream::connect(addr).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    (target, shutdown_tx)
}

#[test]
fn grpc_hub_user_service_crud() {
    let (target, _shutdown) = spawn_server();
    let hub = GrpcClientHub::connect(&target).expect("hub connect");

    assert_eq!(hub.list_users(100, 0).expect("list").len(), 0);

    let created = hub.create_user("Gateway User").expect("create");
    assert_eq!(created.name, "Gateway User");

    let fetched = hub
        .get_user(&created.id)
        .expect("get")
        .expect("user present");
    assert_eq!(fetched.id, created.id);
    assert_eq!(fetched.name, "Gateway User");

    let updated = hub
        .update_user(&created.id, Some("Renamed"))
        .expect("update")
        .expect("user updated");
    assert_eq!(updated.name, "Renamed");

    let list = hub.list_users(100, 0).expect("list");
    assert!(list
        .iter()
        .any(|u| u.id == created.id && u.name == "Renamed"));

    assert!(hub.delete_user(&created.id).expect("delete"));
    assert!(!hub.delete_user(&created.id).expect("already gone"));

    let _ = _shutdown.send(());
}

#[test]
fn grpc_hub_not_found_maps_to_status() {
    let (target, _shutdown) = spawn_server();
    let hub = GrpcClientHub::connect(&target).expect("hub connect");

    let err = hub
        .get_user("does-not-exist")
        .expect_err("should be not found");
    assert_eq!(tonic::Code::NotFound, err.code());

    let _ = _shutdown.send(());
}

#[test]
fn grpc_hub_internal_service() {
    let (target, _shutdown) = spawn_server();
    let hub = GrpcClientHub::connect(&target).expect("hub connect");

    assert!(hub.health_check().expect("health"));
    let ts = hub.get_timestamp().expect("timestamp");
    assert!(ts.as_secs() > 0);

    let _ = _shutdown.send(());
}
