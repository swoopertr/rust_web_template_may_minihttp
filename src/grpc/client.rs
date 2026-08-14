//! gRPC clients for making outgoing service-to-service calls.
//!
//! These helpers wrap the generated tonic clients and translate between the
//! protobuf wire types and the shared [`crate::models`] types, so callers in
//! this service can invoke other services using the same domain objects used by
//! the HTTP layer.

use std::time::Duration;

use tonic::transport::Channel;
use tonic::{Request, Status};

use crate::grpc::proto::{
    internal_service_client::InternalServiceClient,
    user_service_client::UserServiceClient,
    GetTimestampRequest, GetUserRequest, HealthCheckRequest, ListUsersRequest,
    UpdateUserRequest, DeleteUserRequest, CreateUserRequest,
};
use crate::models::User;

#[derive(Clone)]
pub struct UserManagementClient {
    inner: UserServiceClient<Channel>,
    endpoint: String,
}

impl UserManagementClient {
    pub async fn connect(
        endpoint: impl AsRef<str>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let channel = Channel::from_shared(endpoint.as_ref().to_string())?
            .connect()
            .await?;
        Ok(Self {
            inner: UserServiceClient::new(channel),
            endpoint: endpoint.as_ref().to_string(),
        })
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub async fn get_user(&mut self, id: &str) -> Result<Option<User>, Status> {
        let resp = self
            .inner
            .get_user(Request::new(GetUserRequest {
                id: id.to_string(),
            }))
            .await?;
        Ok(resp
            .into_inner()
            .user
            .map(|u| User {
                id: u.id,
                name: u.name,
            }))
    }

    pub async fn list_users(&mut self, limit: usize, offset: usize) -> Result<Vec<User>, Status> {
        let resp = self
            .inner
            .list_users(Request::new(ListUsersRequest {
                limit: limit as u32,
                offset: offset as u32,
            }))
            .await?;
        Ok(resp
            .into_inner()
            .users
            .into_iter()
            .map(|u| User {
                id: u.id,
                name: u.name,
            })
            .collect())
    }

    pub async fn create_user(&mut self, name: &str) -> Result<User, Status> {
        let resp = self
            .inner
            .create_user(Request::new(CreateUserRequest {
                name: name.to_string(),
            }))
            .await?;
        let u = resp
            .into_inner()
            .user
            .ok_or_else(|| Status::internal("create_user returned no user"))?;
        Ok(User { id: u.id, name: u.name })
    }

    pub async fn update_user(&mut self, id: &str, name: Option<&str>) -> Result<Option<User>, Status> {
        let resp = self
            .inner
            .update_user(Request::new(UpdateUserRequest {
                id: id.to_string(),
                name: name.map(|n| n.to_string()),
            }))
            .await?;
        Ok(resp
            .into_inner()
            .user
            .map(|u| User {
                id: u.id,
                name: u.name,
            }))
    }

    pub async fn delete_user(&mut self, id: &str) -> Result<bool, Status> {
        let resp = self
            .inner
            .delete_user(Request::new(DeleteUserRequest {
                id: id.to_string(),
            }))
            .await?;
        Ok(resp.into_inner().deleted)
    }
}

#[derive(Clone)]
pub struct InternalClient {
    inner: InternalServiceClient<Channel>,
    endpoint: String,
}

impl InternalClient {
    pub async fn connect(
        endpoint: impl AsRef<str>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let channel = Channel::from_shared(endpoint.as_ref().to_string())?
            .connect()
            .await?;
        Ok(Self {
            inner: InternalServiceClient::new(channel),
            endpoint: endpoint.as_ref().to_string(),
        })
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub async fn health_check(&mut self) -> Result<bool, Status> {
        let resp = self
            .inner
            .health_check(Request::new(HealthCheckRequest {}))
            .await?;
        Ok(resp.into_inner().ok)
    }

    pub async fn get_timestamp(&mut self) -> Result<Duration, Status> {
        let resp = self
            .inner
            .get_timestamp(Request::new(GetTimestampRequest {}))
            .await?;
        let inner = resp.into_inner();
        Ok(Duration::new(
            inner.unix_seconds as u64,
            inner.unix_nanos as u32,
        ))
    }
}
