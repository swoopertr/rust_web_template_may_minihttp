use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct UserList {
    pub users: Vec<User>,
    pub limit: String,
    pub offset: String,
}

#[derive(Debug, Serialize)]
pub struct User {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct SearchResults {
    pub results: Vec<String>,
    pub query: String,
    pub limit: String,
}

#[derive(Debug, Serialize)]
pub struct HealthCheck {
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct NotFound {
    pub error: String,
}

#[derive(Debug, Serialize)]
pub struct TimestampResponse {
    pub timestamp: u128,
    pub formatted: String,
}