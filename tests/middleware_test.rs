use rust_web_template_may_minihttp::handlers::generate_request_id;
use rust_web_template_may_minihttp::middleware::RateLimiter;

#[test]
fn test_generate_request_id_uniqueness() {
    let id1 = generate_request_id();
    let id2 = generate_request_id();

    assert!(id1.starts_with("req_"));
    assert!(id2.starts_with("req_"));
    assert_ne!(id1, id2);
}

#[test]
fn test_rate_limiter_bounds() {
    let limiter = RateLimiter::new(2);

    assert_eq!(limiter.remaining(), 2);
    assert!(limiter.check_limit()); // 1st request -> ok
    assert_eq!(limiter.remaining(), 1);
    assert!(limiter.check_limit()); // 2nd request -> ok
    assert_eq!(limiter.remaining(), 0);
    assert!(!limiter.check_limit()); // 3rd request -> exceeded limit!

    limiter.reset();
    assert_eq!(limiter.remaining(), 2);
    assert!(limiter.check_limit());
}
