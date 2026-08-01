use may_minihttp::{Request, Response};

use super::{get_query_param, log_request, HandlerResult, send_json};
use crate::models::{User, UserList};

pub fn users_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "users_list");
    let query = req.path().split('?').nth(1).unwrap_or("");

    let limit = get_query_param(query, "limit").unwrap_or("10");
    let offset = get_query_param(query, "offset").unwrap_or("0");

    let users = UserList {
        users: Vec::new(),
        limit: limit.to_string(),
        offset: offset.to_string(),
    };
    send_json(rsp, 200, "OK", &users)?;
    Ok(())
}

pub fn user_detail_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&req, "user_detail");
    let parts: Vec<&str> = req.path().split('/').collect();
    let id = parts.get(3).copied().unwrap_or("unknown");

    let user = User {
        id: id.to_string(),
        name: format!("User {}", id),
    };
    send_json(rsp, 200, "OK", &user)?;
    Ok(())
}
