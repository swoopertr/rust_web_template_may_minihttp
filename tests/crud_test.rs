use rust_web_template_may_minihttp::handlers::users::{
    create_user_handler, delete_user_handler, update_user_handler, user_detail_handler,
    users_handler,
};
use rust_web_template_may_minihttp::models::{CreateUserPayload, UpdateUserPayload};
use rust_web_template_may_minihttp::router::Router;

#[test]
fn test_create_user_payload_deserialization() {
    let json = r#"{"name":"Alice"}"#;
    let payload: CreateUserPayload = serde_json::from_str(json).unwrap();
    assert_eq!(payload.name, "Alice");
}

#[test]
fn test_update_user_payload_deserialization() {
    let json = r#"{"name":"Bob"}"#;
    let payload: UpdateUserPayload = serde_json::from_str(json).unwrap();
    assert_eq!(payload.name, Some("Bob".into()));
}

#[test]
fn test_crud_router_registration() {
    let router = Router::new()
        .route("GET", "/api/v1/users", users_handler)
        .route("POST", "/api/v1/users", create_user_handler)
        .route("GET", "/api/v1/users/:id", user_detail_handler)
        .route("PUT", "/api/v1/users/:id", update_user_handler)
        .route("DELETE", "/api/v1/users/:id", delete_user_handler);

    let _cloned = router.clone();
}
