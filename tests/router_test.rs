use rust_web_template_may_minihttp::handlers::not_found;
use rust_web_template_may_minihttp::router::Router;

#[test]
fn test_router_builder() {
    let router = Router::new()
        .route("GET", "/api/v1/users", not_found)
        .route("GET", "/api/v1/users/:id", not_found)
        .fallback(not_found);

    let _cloned = router.clone();
}
