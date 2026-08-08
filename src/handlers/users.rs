use may_minihttp::{Request, Response};

use super::{
    add_default_headers, get_query_param, log_request, parse_json_body, send_error, send_json,
    HandlerResult,
};
use crate::db::get_user_db;
use crate::models::{CreateUserPayload, UpdateUserPayload, UserList};

pub fn users_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "users_list");
    let query = req.path().split('?').nth(1).unwrap_or("");

    let limit_str = get_query_param(query, "limit").unwrap_or("10");
    let offset_str = get_query_param(query, "offset").unwrap_or("0");

    let limit: usize = limit_str.parse().unwrap_or(10);
    let offset: usize = offset_str.parse().unwrap_or(0);

    let db = get_user_db();
    let users = db.list_users(limit, offset);

    let user_list = UserList {
        users,
        limit: limit_str.to_string(),
        offset: offset_str.to_string(),
    };
    send_json(rsp, 200, "OK", &user_list)?;
    Ok(())
}

pub fn create_user_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "create_user");
    match parse_json_body::<CreateUserPayload>(req) {
        Ok(payload) => {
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

            let db = get_user_db();
            let user = db.create_user(trimmed_name);
            rsp.header(format!("Location: /api/v1/users/{}", user.id));
            send_json(rsp, 201, "Created", &user)?;
            Ok(())
        }
        Err(err) => send_error(
            rsp,
            400,
            "Bad Request",
            "invalid_json_body",
            format!("Failed to parse request body: {}", err),
            None,
        ),
    }
}

pub fn user_detail_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "user_detail");
    let path = req.path().split('?').next().unwrap_or("/");
    let id = path.trim_end_matches('/').split('/').last().unwrap_or("unknown");

    let db = get_user_db();
    if let Some(user) = db.get_user(id) {
        send_json(rsp, 200, "OK", &user)?;
        Ok(())
    } else {
        send_error(
            rsp,
            404,
            "Not Found",
            "user_not_found",
            format!("User with id '{}' was not found.", id),
            None,
        )
    }
}

pub fn update_user_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "update_user");
    let path = req.path().split('?').next().unwrap_or("/");
    let id = path.trim_end_matches('/').split('/').last().unwrap_or("unknown").to_string();

    match parse_json_body::<UpdateUserPayload>(req) {
        Ok(payload) => {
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

            let db = get_user_db();
            if let Some(user) = db.update_user(&id, payload.name.as_deref()) {
                send_json(rsp, 200, "OK", &user)?;
                Ok(())
            } else {
                send_error(
                    rsp,
                    404,
                    "Not Found",
                    "user_not_found",
                    format!("User with id '{}' was not found.", id),
                    None,
                )
            }
        }
        Err(err) => send_error(
            rsp,
            400,
            "Bad Request",
            "invalid_json_body",
            format!("Failed to parse request body: {}", err),
            None,
        ),
    }
}

pub fn delete_user_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "delete_user");
    let path = req.path().split('?').next().unwrap_or("/");
    let id = path.trim_end_matches('/').split('/').last().unwrap_or("unknown");

    let db = get_user_db();
    if db.delete_user(id) {
        rsp.status_code(204, "No Content");
        add_default_headers(rsp);
        Ok(())
    } else {
        send_error(
            rsp,
            404,
            "Not Found",
            "user_not_found",
            format!("User with id '{}' was not found.", id),
            None,
        )
    }
}
