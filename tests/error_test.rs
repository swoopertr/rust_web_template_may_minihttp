use rust_web_template_may_minihttp::models::{ApiErrorResponse, ErrorDetails};

#[test]
fn test_error_response_without_field_serialization() {
    let error = ApiErrorResponse {
        error: ErrorDetails {
            code: "resource_not_found".into(),
            message: "The requested resource was not found.".into(),
            field: None,
        },
    };

    let json = serde_json::to_string(&error).unwrap();
    assert_eq!(
        json,
        r#"{"error":{"code":"resource_not_found","message":"The requested resource was not found."}}"#
    );
}

#[test]
fn test_error_response_with_field_serialization() {
    let error = ApiErrorResponse {
        error: ErrorDetails {
            code: "invalid_email".into(),
            message: "The email address is not valid.".into(),
            field: Some("email".into()),
        },
    };

    let json = serde_json::to_string(&error).unwrap();
    assert_eq!(
        json,
        r#"{"error":{"code":"invalid_email","message":"The email address is not valid.","field":"email"}}"#
    );
}
