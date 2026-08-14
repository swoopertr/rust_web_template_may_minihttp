//! gRPC service implementations for internal, service-to-service communication.
//!
//! [`UserServiceImpl`] exposes the user CRUD surface over gRPC, reusing the
//! shared [`crate::db::get_user_db`] repository so the in-memory store stays a
//! single source of truth for the process. [`InternalServiceImpl`] provides
//! lightweight health and timestamp RPCs typically used by orchestrators and
//! peer services for liveness/readiness probes.

use std::time::{SystemTime, UNIX_EPOCH};

use tonic::{async_trait, Request, Response, Status};

use crate::db::get_user_db;
use crate::grpc::proto::{
    internal_service_server::InternalService,
    user_service_server::UserService,
    CreateUserRequest, CreateUserResponse, DeleteUserRequest, DeleteUserResponse,
    GetUserRequest, GetUserResponse, ListUsersRequest, ListUsersResponse,
    UpdateUserRequest, UpdateUserResponse, User as UserMsg, HealthCheckRequest,
    HealthCheckResponse, GetTimestampRequest, GetTimestampResponse,
};
use crate::models::User;

fn model_to_msg(user: &User) -> UserMsg {
    UserMsg {
        id: user.id.clone(),
        name: user.name.clone(),
    }
}

#[derive(Debug, Default, Clone)]
pub struct UserServiceImpl;

impl UserServiceImpl {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl UserService for UserServiceImpl {
    async fn get_user(
        &self,
        request: Request<GetUserRequest>,
    ) -> Result<Response<GetUserResponse>, Status> {
        let id = request.into_inner().id;
        match get_user_db().get_user(&id) {
            Some(user) => Ok(Response::new(GetUserResponse {
                user: Some(model_to_msg(&user)),
            })),
            None => Err(Status::not_found(format!("user {id} not found"))),
        }
    }

    async fn list_users(
        &self,
        request: Request<ListUsersRequest>,
    ) -> Result<Response<ListUsersResponse>, Status> {
        let inner = request.into_inner();
        let limit = inner.limit as usize;
        let offset = inner.offset as usize;

        let db = get_user_db();
        let total = db.count_users() as u32;
        let users: Vec<UserMsg> = db
            .list_users(limit, offset)
            .into_iter()
            .map(|u| model_to_msg(&u))
            .collect();

        Ok(Response::new(ListUsersResponse { users, total }))
    }

    async fn create_user(
        &self,
        request: Request<CreateUserRequest>,
    ) -> Result<Response<CreateUserResponse>, Status> {
        let name = request.into_inner().name;
        if name.trim().is_empty() {
            return Err(Status::invalid_argument("name must not be empty"));
        }
        let user = get_user_db().create_user(&name);
        Ok(Response::new(CreateUserResponse {
            user: Some(model_to_msg(&user)),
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

        match get_user_db().update_user(&inner.id, inner.name.as_deref()) {
            Some(user) => Ok(Response::new(UpdateUserResponse {
                user: Some(model_to_msg(&user)),
            })),
            None => Err(Status::not_found(format!("user {} not found", inner.id))),
        }
    }

    async fn delete_user(
        &self,
        request: Request<DeleteUserRequest>,
    ) -> Result<Response<DeleteUserResponse>, Status> {
        let id = request.into_inner().id;
        if get_user_db().delete_user(&id) {
            Ok(Response::new(DeleteUserResponse { deleted: true }))
        } else {
            Err(Status::not_found(format!("user {id} not found")))
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct InternalServiceImpl;

impl InternalServiceImpl {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl InternalService for InternalServiceImpl {
    async fn health_check(
        &self,
        _request: Request<HealthCheckRequest>,
    ) -> Result<Response<HealthCheckResponse>, Status> {
        let db = get_user_db();
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| db.list_users(0, 0))).is_ok();
        Ok(Response::new(HealthCheckResponse {
            ok,
            status: if ok { "ok" } else { "degraded" }.to_string(),
        }))
    }

    async fn get_timestamp(
        &self,
        _request: Request<GetTimestampRequest>,
    ) -> Result<Response<GetTimestampResponse>, Status> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Ok(Response::new(GetTimestampResponse {
            unix_seconds: now.as_secs() as i64,
            unix_nanos: now.subsec_nanos() as i64,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn timestamp_is_current() {
        let svc = InternalServiceImpl::new();
        let resp = svc
            .get_timestamp(Request::new(GetTimestampRequest {}))
            .await
            .unwrap();
        let inner = resp.into_inner();
        assert!(inner.unix_seconds > 0);
    }
}
