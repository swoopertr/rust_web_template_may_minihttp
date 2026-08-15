//! User endpoints — thin HTTP→gRPC proxy handlers.
//!
//! These handlers do not hold user state directly. They forward to the inner
//! `UserService` microservice through the process-wide [`crate::grpc::hub`] and
//! translate the results (and upstream `tonic::Status` failures) into HTTP
//! responses, so the edge stays a pure gateway.

use may_minihttp::{Request, Response};
use tonic::Status;

use super::{get_query_param, log_request, parse_json_body, send_error, send_json, HandlerResult};
use crate::grpc::hub::{self, status_to_http_code};
use crate::models::{CreateUserPayload, UpdateUserPayload, UserList};

fn upstream_error(rsp: &mut Response<'_>, status: Status) -> HandlerResult {
    let (code, msg) = status_to_http_code(&status);
    send_error(
        rsp,
        code,
        msg,
        "upstream_error",
        format!("upstream service failure: {}", status.message()),
        None,
    )
}

pub fn users_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "users_list");
    let query = req.path().split('?').nth(1).unwrap_or("");

    let limit = get_query_param(query, "limit")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(10);
    let offset = get_query_param(query, "offset")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);

    match hub::get().list_users(limit, offset) {
        Ok(users) => {
            let list = UserList {
                users,
                limit: limit.to_string(),
                offset: offset.to_string(),
            };
            send_json(rsp, 200, "OK", &list)?;
            Ok(())
        }
        Err(status) => upstream_error(rsp, status),
    }
}

pub fn create_user_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "create_user");
    let payload = match parse_json_body::<CreateUserPayload>(req) {
        Ok(p) => p,
        Err(err) => {
            return send_error(
                rsp,
                400,
                "Bad Request",
                "invalid_json_body",
                format!("Failed to parse request body: {}", err),
                None,
            );
        }
    };

    let trimmed_name = payload.name.trim();
    if trimmed_name.is_empty() {
        return send_error(
            rsp,
            422,
            "Unprocessable Entity",
            "validation_failed",
            "User name cannot be empty.",
            Some("name".to_string()),
        );
    }

    match hub::get().create_user(trimmed_name) {
        Ok(user) => {
            rsp.header(format!("Location: /api/v1/users/{}", user.id));
            send_json(rsp, 201, "Created", &user)?;
            Ok(())
        }
        Err(status) => upstream_error(rsp, status),
    }
}

pub fn user_detail_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "user_detail");
    let path = req.path().split('?').next().unwrap_or("/");
    let id = path
        .trim_end_matches('/')
        .split('/')
        .next_back()
        .unwrap_or("unknown");

    match hub::get().get_user(id) {
        Ok(Some(user)) => {
            send_json(rsp, 200, "OK", &user)?;
            Ok(())
        }
        Ok(None) => send_error(
            rsp,
            404,
            "Not Found",
            "user_not_found",
            format!("User with id '{}' was not found.", id),
            None,
        ),
        Err(status) => upstream_error(rsp, status),
    }
}

pub fn update_user_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "update_user");
    let path = req.path().split('?').next().unwrap_or("/");
    let id = path
        .trim_end_matches('/')
        .split('/')
        .next_back()
        .unwrap_or("unknown")
        .to_string();

    let payload = match parse_json_body::<UpdateUserPayload>(req) {
        Ok(p) => p,
        Err(err) => {
            return send_error(
                rsp,
                400,
                "Bad Request",
                "invalid_json_body",
                format!("Failed to parse request body: {}", err),
                None,
            );
        }
    };

    if let Some(ref name) = payload.name {
        if name.trim().is_empty() {
            return send_error(
                rsp,
                422,
                "Unprocessable Entity",
                "validation_failed",
                "User name cannot be empty.",
                Some("name".to_string()),
            );
        }
    }

    match hub::get().update_user(&id, payload.name.as_deref()) {
        Ok(Some(user)) => {
            send_json(rsp, 200, "OK", &user)?;
            Ok(())
        }
        Ok(None) => send_error(
            rsp,
            404,
            "Not Found",
            "user_not_found",
            format!("User with id '{}' was not found.", id),
            None,
        ),
        Err(status) => upstream_error(rsp, status),
    }
}

pub fn delete_user_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "delete_user");
    let path = req.path().split('?').next().unwrap_or("/");
    let id = path
        .trim_end_matches('/')
        .split('/')
        .next_back()
        .unwrap_or("unknown");

    match hub::get().delete_user(id) {
        Ok(true) => {
            rsp.status_code(204, "No Content");
            super::add_default_headers(rsp);
            Ok(())
        }
        Ok(false) => send_error(
            rsp,
            404,
            "Not Found",
            "user_not_found",
            format!("User with id '{}' was not found.", id),
            None,
        ),
        Err(status) => upstream_error(rsp, status),
    }
}
