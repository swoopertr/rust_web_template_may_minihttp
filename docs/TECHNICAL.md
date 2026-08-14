# Technical Documentation

## Overview

`rust_web_template_may_minihttp` is a concise Rust web API template using the `may_minihttp` HTTP service. It demonstrates a minimal but practical architecture for building CRUD-style APIs with clear extension points (middleware, storage backend, routing).

Goals:
- Simple, readable code for teaching and bootstrapping small services
- Clear abstractions for swapping storage and adding middleware
- Test coverage for core components (router, db, handlers, middleware)

## High-level Architecture

- Entry point: `src/main.rs` — builds `Router`, registers routes and starts the server.
- Router: `src/router.rs` — lightweight router supporting exact, parameterized (`:id` or `{id}`) and prefix routes, plus fallback handlers.
- Handlers: `src/handlers/*` — endpoint implementations and shared utilities (JSON helpers, error formatting, CORS headers, request logging).
- Models: `src/models/mod.rs` — types used for request/response payloads and error shapes (serde-annotated).
- Storage: `src/db.rs` — `UserRepository` trait + in-memory `UserDb` implementation; global `OnceLock` provider `get_user_db()`.
- Middleware: `src/middleware/mod.rs` — `Logger` wrapper and a simple `RateLimiter` component.

## Components

### Router (`src/router.rs`)

- Public type: `Router` with builder-style APIs:
  - `route(method, path, handler)` — exact or parameterized routes
  - `route_prefix(method, prefix, handler)` — prefix-based matching
  - `fallback(handler)` — handler when no match
- Matching algorithm: splits path into segments, supports `Static` and `Param` segments; compares segment lengths and names.

Limitations:
- Not optimized for very large route sets; intended for clarity over performance.

### Handlers (`src/handlers/mod.rs` and `src/handlers/users.rs`)

- Shared helpers:
  - `send_json` and `send_error` — consistent JSON responses and errors
  - `add_default_headers` — sets `Content-Type` and permissive CORS headers
  - `parse_json_body<T>` — deserializes JSON bodies from a `Request`
  - `log_request` + `LogGuard` — per-handler logging with timing via RAII
- Endpoints include:
  - `index_handler` — `GET /`
  - `health_handler` — `GET /health`
  - `search_handler` — `GET /api/v1/search?q=...` (placeholder)
  - `timestamp_handler` — `GET /api/v1/timestamp`
  - CORS preflight: `options_preflight_handler`
  - Users CRUD: `users_handler`, `create_user_handler`, `user_detail_handler`, `update_user_handler`, `delete_user_handler`

Behavior notes:
- `create_user_handler` validates non-empty `name` and returns `201 Created` with `Location` header.
- `update_user_handler` accepts partial updates via `UpdateUserPayload`.

### Models (`src/models/mod.rs`)

- `User` — `{ id: String, name: String }`
- `CreateUserPayload` — `{ name: String }`
- `UpdateUserPayload` — `{ name: Option<String> }`
- `ApiErrorResponse` / `ErrorDetails` — structured errors with optional `field`
- Misc: `UserList`, `SearchResults`, `HealthCheck`, `TimestampResponse`

### Storage / DB (`src/db.rs`)

- Trait: `UserRepository` defines the interface for user persistence (list, get, create, update, delete).
- Default implementation: `UserDb` — in-memory HashMap protected by `RwLock` and an `AtomicU64` for incremental IDs.
- Global accessor: `get_user_db()` returns a `&'static dyn UserRepository` backed by a `OnceLock<UserDb>::get_or_init(UserDb::new_seeded)`.

Thread-safety:
- `UserDb` uses `Arc<RwLock<HashMap<...>>>` for concurrent access and `AtomicU64` for ID generation.

Extension:
- To use a real DB, implement `UserRepository` for a new struct (e.g., `PostgresUserRepository`) and change the initializer passed to `GLOBAL_DB.get_or_init(...)` in `get_user_db()`.

### Middleware (`src/middleware/mod.rs`)

- `Logger` — wraps any `HttpService` and logs incoming requests, completion status, and duration.
- `RateLimiter` — simple atomic counter based limiter with `check_limit`, `reset`, and `remaining` helpers.

Usage patterns:
- Global: wrap the entire router/service to log all requests with a single logging boundary.
- Per-endpoint: use `log_request()` + `LogGuard` for endpoint-local, RAII-style timing and logging.

### gRPC / Service-to-Service Internal Communication (`src/grpc/`, `proto/internal.proto`, `src/bin/grpc_server.rs`)

`tonic` (tokio-based) provides the gRPC layer for internal peer-to-peer calls; `may_minihttp`
uses the `may` runtime, so the gRPC server ships as a **separate binary** rather than inside the
HTTP process (the two runtimes do not share an executor). Both binaries link the same library
crate, so `UserService`/`InternalService` reuse the shared `UserRepository` trait and
`get_user_db()`, keeping user state a single source of truth per process.

- `proto/internal.proto` — protobuf contract (compiled at build time via `build.rs`). Defines
  `UserService` (CRUD) and `InternalService` (`HealthCheck`, `GetTimestamp`). `protoc` is supplied
  by the `protoc-bin-vendored` build dependency (no system protoc needed).
- `src/grpc/proto.rs` — `tonic::include_proto!` re-export of the generated types.
- `src/grpc/service.rs` — `UserServiceImpl` and `InternalServiceImpl` (tonic `Service` trait
  implementations) that delegate to `get_user_db()` and map between `crate::models::User` and the
  protobuf `User`.
- `src/grpc/client.rs` — `UserManagementClient` and `InternalClient` for **outgoing** gRPC calls,
  translating responses back into `crate::models` types.
- `src/bin/grpc_server.rs` — tokio entry point: loads `ServerConfig`, binds the gRPC listener,
  registers both services and serves.
- `src/config.rs` — `GRPC_BIND_ADDR` (default `127.0.0.1:50051`), also `BIND_ADDR` for HTTP.

Service mapping (gRPC ↔ shared store):
- `CreateUser` → `UserRepository::create_user` (validates non-empty name).
- `GetUser` → `get_user`; returns `NOT_FOUND` when absent.
- `ListUsers` → `list_users(limit, offset)` with an accurate `total` computed from the full set.
- `UpdateUser` → `update_user` with optional name (partial update); `NOT_FOUND` when absent.
- `DeleteUser` → `delete_user`; `NOT_FOUND` when the user was already absent.

## API Reference

All endpoints return JSON unless otherwise noted.

- GET `/` — 200 text/plain
  - Body: `Welcome to may_minihttp!`

- GET `/health` — 200 JSON
  - Response: `{ "status": "ok" }`

- GET `/api/v1/users` — 200 JSON
  - Query: `?limit={n}&offset={n}` (defaults `10` and `0`)
  - Response: `UserList` `{ users: [User], limit: "...", offset: "..." }`

- POST `/api/v1/users` — 201 JSON
  - Request JSON: `CreateUserPayload` `{ "name": "Alice" }`
  - Validations: non-empty trimmed `name`
  - Response: created `User`, `Location` header set to `/api/v1/users/{id}`
  - Error: `400 Bad Request` for invalid JSON; `422 Unprocessable Entity` for validation

- GET `/api/v1/users/:id` — 200 JSON or 404
  - Response: `User` or `ApiErrorResponse` with `user_not_found`

- PUT `/api/v1/users/:id` — 200 JSON or 404
  - Request JSON: `UpdateUserPayload` `{ "name": Opt<String> }`
  - Partial updates allowed. Empty `name` returns `422`.

- DELETE `/api/v1/users/:id` — 204 No Content or 404

- GET `/api/v1/search` — 200 JSON (placeholder)
  - Query: `?q=...&limit=...`

- GET `/api/v1/timestamp` — 200 JSON
  - Response: `TimestampResponse` with `timestamp` (ms) and `formatted` (secs)

Error response shape example:

```json
{
  "error": {
    "code": "user_not_found",
    "message": "User with id '42' was not found.",
    "field": null
  }
}
```

## Logging and Request Correlation

- Per-request correlation: `handlers::generate_request_id()` produces `req_{unix_secs}_{counter}` IDs used by `log_request()`.
- Global logging via `env_logger` is configured in `main`; use the `LOG_LEVEL` and `LOG_NAME` environment variables when using `middleware::LogConfig::from_env()`.

## Testing

- Run `cargo test` to execute unit and integration tests under `tests/` and module-level tests.
- Tests cover router parsing and matching, in-memory DB CRUD, model serialization, handler payload parsing, middleware behavior, and the gRPC service/client (in-process tonic server + client round-trips in `tests/grpc_test.rs`).

## Deployment & Production Considerations

- Replace in-memory `UserDb` with a persistent repository for real deployments.
- Run the gRPC server as a separate process (`cargo run --bin grpc_server`) behind an internal
  network listener; because it uses tokio while the HTTP edge uses `may`, the two do not share a
  process. With a real shared `UserRepository` (e.g. PostgreSQL), both binaries then operate on
  the same backing store.
- Harden CORS rules in `add_default_headers` instead of the current permissive wildcard.
- Add configuration for bind address, TLS, and logging via environment variables or a config file.
- Consider using a production-ready async runtime and HTTP server for high throughput.

## Concurrency & Performance Notes

- `UserDb` uses `RwLock` which allows multiple concurrent readers but blocks writers; for high write loads, consider sharded maps or a dedicated DB.
- Router matching is O(N_routes) per request; acceptable for small apps but consider a trie or radix-tree router for larger route sets.

## Common Extension Examples

1. Add PostgreSQL repository

   - Implement `UserRepository` for a `PostgresUserRepository` that uses a connection pool (e.g., `sqlx` or `diesel`).
   - Replace `get_user_db()` initializer to construct and return your repository instance (may require boxing or other lifetime handling).

2. Add authentication middleware

   - Implement an `Auth` middleware that wraps `HttpService` and validates tokens/headers before dispatching to the inner service.

3. Improve configuration

   - Replace `ServerConfig::load()` with environment-driven parsing (e.g., `RUST_LOG`, `BIND_ADDR`, DB connection string).

## File Map

- `src/main.rs` — bootstrap and route registration (HTTP edge)
- `src/bin/grpc_server.rs` — tokio entry point for the gRPC internal server
- `src/router.rs` — router implementation and tests
- `src/handlers/mod.rs` — shared helper functions and simple endpoints
- `src/handlers/users.rs` — users CRUD handlers
- `src/db.rs` — `UserRepository` trait and `UserDb` implementation
- `src/middleware/mod.rs` — middleware implementations and tests
- `src/models/mod.rs` — serde models and API types
- `src/grpc/` — gRPC service impls, client helpers, and generated proto types
- `proto/internal.proto` — protobuf contract for `UserService` and `InternalService`
- `build.rs` — compiles the protobuf contract (vendored protoc)
- `tests/` — integration-style tests and unit tests

## Questions & Next Steps

- Add an example `PostgresUserRepository` and DB migration scripts?  
- Provide a small Postman/OpenAPI spec or generate an `openapi.yaml` for the endpoints?  
- Harden CORS and production configuration with example env variables?

Tell me which of these you'd like and I'll implement it.
