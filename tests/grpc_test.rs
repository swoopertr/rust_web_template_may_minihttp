use rust_web_template_may_minihttp::db::{init_user_db, DatabaseConfig, DbInitError};
use rust_web_template_may_minihttp::grpc::proto::{
    internal_service_client::InternalServiceClient,
    internal_service_server::InternalServiceServer, user_service_client::UserServiceClient,
    user_service_server::UserServiceServer, CreateUserRequest, DeleteUserRequest,
    GetTimestampRequest, GetUserRequest, HealthCheckRequest, ListUsersRequest,
    UpdateUserRequest,
};
use rust_web_template_may_minihttp::grpc::service::{InternalServiceImpl, UserServiceImpl};
use rust_web_template_may_minihttp::grpc::client::{InternalClient, UserManagementClient};
use tonic::Request;

fn init_test_db() {
    let config = DatabaseConfig {
        url: "memory".to_string(),
        seed: false,
    };
    match init_user_db(&config) {
        Ok(()) | Err(DbInitError::AlreadyInitialized) => {}
        Err(e) => panic!("failed to initialize test database: {e}"),
    }
}

fn bind() -> (tokio::net::TcpListener, std::net::SocketAddr) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let tokio_listener = tokio::net::TcpListener::from_std(listener).unwrap();
    let addr = tokio_listener.local_addr().unwrap();
    (tokio_listener, addr)
}

#[tokio::test]
async fn grpc_user_service_end_to_end() {
    init_test_db();
    let (listener, addr) = bind();

    tokio::spawn(
        tonic::transport::Server::builder()
            .add_service(UserServiceServer::new(UserServiceImpl::new()))
            .add_service(InternalServiceServer::new(InternalServiceImpl::new()))
            .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(
                listener,
            )),
    );

    let mut client = UserServiceClient::connect(format!("http://{addr}"))
        .await
        .unwrap();

    let created = client
        .create_user(Request::new(CreateUserRequest {
            name: "S2S User".into(),
        }))
        .await
        .unwrap();
    let id = created.into_inner().user.unwrap().id;

    let got = client
        .get_user(Request::new(GetUserRequest { id: id.clone() }))
        .await
        .unwrap();
    assert_eq!(got.into_inner().user.unwrap().name, "S2S User");

    let upd = client
        .update_user(Request::new(UpdateUserRequest {
            id: id.clone(),
            name: Some("Renamed".into()),
        }))
        .await
        .unwrap();
    assert_eq!(upd.into_inner().user.unwrap().name, "Renamed");

    let list = client
        .list_users(Request::new(ListUsersRequest {
            limit: 100,
            offset: 0,
        }))
        .await
        .unwrap();
    assert!(list
        .into_inner()
        .users
        .iter()
        .any(|u| u.id == id && u.name == "Renamed"));

    let del = client
        .delete_user(Request::new(DeleteUserRequest { id: id.clone() }))
        .await
        .unwrap();
    assert!(del.into_inner().deleted);

    let err = client
        .delete_user(Request::new(DeleteUserRequest { id }))
        .await
        .unwrap_err();
    assert_eq!(err.code(), tonic::Code::NotFound);
}

#[tokio::test]
async fn grpc_internal_service_end_to_end() {
    init_test_db();
    let (listener, addr) = bind();

    tokio::spawn(
        tonic::transport::Server::builder()
            .add_service(InternalServiceServer::new(InternalServiceImpl::new()))
            .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(
                listener,
            )),
    );

    let mut internal = InternalServiceClient::connect(format!("http://{addr}"))
        .await
        .unwrap();

    let health = internal
        .health_check(Request::new(HealthCheckRequest {}))
        .await
        .unwrap();
    assert!(health.into_inner().ok);

    let ts = internal
        .get_timestamp(Request::new(GetTimestampRequest {}))
        .await
        .unwrap();
    assert!(ts.into_inner().unix_seconds > 0);
}

#[tokio::test]
async fn grpc_client_wrapper_end_to_end() {
    init_test_db();
    let (listener, addr) = bind();

    tokio::spawn(
        tonic::transport::Server::builder()
            .add_service(UserServiceServer::new(UserServiceImpl::new()))
            .add_service(InternalServiceServer::new(InternalServiceImpl::new()))
            .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(
                listener,
            )),
    );

    let target = format!("http://{addr}");
    let mut users = UserManagementClient::connect(&target).await.unwrap();
    let mut internal = InternalClient::connect(&target).await.unwrap();
    assert_eq!(internal.endpoint(), &target);

    assert!(internal.health_check().await.unwrap());

    let created = users.create_user("Peer Service").await.unwrap();
    let id = created.id.clone();

    let fetched = users.get_user(&id).await.unwrap().unwrap();
    assert_eq!(fetched.name, "Peer Service");

    let updated = users
        .update_user(&id, Some("Peer Service v2"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.name, "Peer Service v2");

    let list = users.list_users(100, 0).await.unwrap();
    assert!(list.iter().any(|u| u.id == id && u.name == "Peer Service v2"));

    assert!(users.delete_user(&id).await.unwrap());
    assert!(users.get_user(&id).await.is_err());
}
