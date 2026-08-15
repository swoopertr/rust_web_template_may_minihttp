# Technical Documentation

## Overview

`rust_web_template_may_minihttp` is a Rust **HTTP edge / API gateway** template.
Public traffic arrives at an `may_minihttp` HTTP server, which proxies domain
requests to inner microservices over gRPC (`tonic`). The gRPC server
implementations live in separate projects; this crate provides the HTTP edge,
the gRPC *client*, and the shared storage/data library that those inner
microservices build on.

Goals:
- Simple, readable gateway code for teaching and bootstrapping small-ish edge services
- Clean abstractions for runtime bridging (may ↔ tokio), middleware, and proxying
- Shared library code (models, `UserRepository`) reusable by inner-service projects
- Test coverage for core components (router, db, handlers, gRPC client hub)

## High-level Architecture

- Entry point: `src/main.rs` — loads `ServerConfig`, initializes the gRPC client
  hub, builds the `Router`, registers routes, and starts the `may_minihttp` server.
- Router: `src/router.rs` — lightweight router supporting exact, parameterized
  (`:id` or `{id}`) and prefix routes, plus fallback handlers.
- Handlers: `src/handlers/*` — endpoint implementations and shared utilities
  (JSON helpers, error formatting, CORS headers, request logging). User handlers
  are thin HTTP→gRPC proxies.
- gRPC client hub: `src/grpc/hub.rs` — `GrpcClientHub` owns a private tokio
  runtime and exposes synchronous methods so may handlers can call upstream
  `UserService`/`InternalService` microservices; initialized process-wide via
  `hub::init` and accessed via `hub::get`.
- Models: `src/models/mod.rs` — shared domain + API response/error types (serde).
- Storage (shared library): `src/db/` — `UserRepository` trait + in-memory
  `UserDb` and `SqlUserRepository`; reused by inner-service projects. The edge
  itself does not persist user data.
- Middleware: `src/middleware/mod.rs` — `Logger` wrapper and a `RateLimiter`.
- gRPC: `src/grpc/` — outbound client only (`hub` + generated `proto`); the
  protobuf contract is compiled in `build.rs` (`protoc-bin-vendored`).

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
  - Users CRUD (proxy to the inner `UserService` via `GrpcClientHub`):
    `users_handler`, `create_user_handler`, `user_detail_handler`,
    `update_user_handler`, `delete_user_handler`. Upstream `tonic::Status`
    codes are mapped to HTTP statuses (e.g. `NOT_FOUND`→404, other→502).

Behavior notes:
- `create_user_handler` validates a non-empty `name` client-side and returns
  `201 Created` with a `Location` header when the upstream service accepts it.
- `update_user_handler` accepts partial updates via `UpdateUserPayload`.

### Models (`src/models/mod.rs`)

- `User` — `{ id: String, name: String }`
- `CreateUserPayload` — `{ name: String }`
- `UpdateUserPayload` — `{ name: Option<String> }`
- `ApiErrorResponse` / `ErrorDetails` — structured errors with optional `field`
- Misc: `UserList`, `SearchResults`, `HealthCheck`, `TimestampResponse`

### Storage / DB (`src/db/`)

This module is **shared library code** for inner microservice projects. The HTTP
edge itself is a stateless gateway — it forwards user requests to the upstream
`UserService` gRPC microservice via `GrpcClientHub` and does not call
`get_user_db()` directly. Implement or run a real `UserService` in a separate
project to serve data.

- Trait: `UserRepository` defines the interface for user persistence (list, get, create, update, delete).
- Default implementations: `UserDb` — in-memory `HashMap` behind `RwLock` + an `AtomicU64`
  for incremental IDs; and `SqlUserRepository` — backed by the sqlx `any` driver
  (SQLite file/`memory:` and Postgres), with in-memory SQLite pinned to a single
  connection so migrations are visible across uses.
- Global accessor: `get_user_db()` returns a `&'static dyn UserRepository` backed
  by a `OnceLock`, initialized once via `init_user_db()` at microservice startup.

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

### gRPC / Client Hub to Inner Microservices (`src/grpc/`, `proto/internal.proto`)

This process is the **HTTP edge / gateway**. It does not run a gRPC *server*;
instead it forwards domain requests to inner microservices (e.g. an inner
`UserService`) over gRPC using a `tonic` client. The gRPC server implementations
live in **separate microservice projects** that consume the shared
`proto/internal.proto` contract.

Because `may_minihttp` runs on the `may` runtime while `tonic` is `tokio`-based
(the two runtimes do not share an executor), `GrpcClientHub` (in
`src/grpc/hub.rs`) owns a private multi-thread tokio runtime. It exposes
**synchronous** methods that may handlers drive via `Runtime::block_on`, so HTTP
handlers can call upstream microservices with ordinary synchronous call sites.
The upstream channel is created lazily (`Endpoint::connect_lazy`), so the edge
boots even when upstream microservices are not yet reachable and tonic
auto-reconnects.

- `proto/internal.proto` — protobuf contract (compiled at build time via
  `build.rs`, with a vendored `protoc` — no system protoc needed). Defines
  `UserService` (CRUD) and `InternalService` (`HealthCheck`, `GetTimestamp`).
- `src/grpc/proto.rs` — `tonic::include_proto!` re-export of the generated types.
- `src/grpc/hub.rs` — `GrpcClientHub` (owns the tokio runtime + lazy upstream
  channel), a process-wide `init`/`get` registry, and a `status_to_http_code`
  helper that maps upstream `tonic::Status` codes to HTTP status codes.
- `src/config.rs` — `USER_SERVICE_ADDR` (default `http://127.0.0.1:50051`) names
  the upstream `UserService` target; `BIND_ADDR` is the public HTTP bind.

HTTP → gRPC proxy mapping:
- `GET /api/v1/users` → `UserService::ListUsers`
- `GET /api/v1/users/:id` → `UserService::GetUser` (`NOT_FOUND` → 404)
- `POST /api/v1/users` → `UserService::CreateUser` (returns `201` + `Location`)
- `PUT /api/v1/users/:id` → `UserService::UpdateUser` (`NOT_FOUND` → 404)
- `DELETE /api/v1/users/:id` → `UserService::DeleteUser` (`NOT_FOUND` → 404)
- Any other upstream gRPC status → `502 Bad Gateway`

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

- The edge is a stateless gateway: user state lives in separate inner microservice
  projects (e.g. an inner `UserService` gRPC server). Run those alongside the edge.
- `USER_SERVICE_ADDR` points the edge at the upstream `UserService`. With a real
  shared `UserRepository` (e.g. PostgreSQL), inner microservices operate on the
  same backing store; the edge only forwards.
- Harden CORS rules in `add_default_headers` instead of the current permissive wildcard.
- Add a `/metrics` endpoint (Prometheus) and switch `log`/`env_logger` to `tracing`
  + OpenTelemetry for distributed tracing (propagate request IDs across HTTP→gRPC).
- Add auth middleware (e.g. JWT validation) at the edge before proxying.
- Add graceful shutdown of the `may_minihttp` server on `SIGINT`/`SIGTERM` so
  orchestrators (k8s) can terminate pods cleanly.
- Consider a production-ready async HTTP runtime for very high throughput; the
  `may` runtime is retained here for small/medium edge workloads.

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
- `src/handler.rs` — top-level `HttpService` (global request logging)
- `src/router.rs` — router implementation and tests
- `src/handlers/mod.rs` — shared helpers (JSON send/error, CORS, request logging)
- `src/handlers/users.rs` — proxy handlers that forward to the inner `UserService` via gRPC
- `src/db/mod.rs` — `UserRepository` trait + `DatabaseConfig`/`DbBackend` + `init_user_db`/`get_user_db`
- `src/db/memory.rs` — in-memory `UserDb` (shared library; used by inner-service projects and tests)
- `src/db/sql.rs` — `SqlUserRepository` backed by the sqlx `any` driver (shared library)
- `src/middleware/mod.rs` — `Logger` decorator + `RateLimiter` and tests
- `src/models/mod.rs` — serde domain + API response/error types
- `src/grpc/mod.rs` — gRPC client module (proto + hub)
- `src/grpc/hub.rs` — `GrpcClientHub`, process-wide `init`/`get` registry, status→HTTP mapping
- `src/grpc/proto.rs` — `tonic::include_proto!` re-export of generated proto types
- `proto/internal.proto` — protobuf contract for `UserService` and `InternalService`
- `build.rs` — compiles the protobuf contract (vendored protoc)
- `tests/` — unit + integration tests (gRPC client tested against an in-process server)

## Questions & Next Steps

- Add an example `PostgresUserRepository` and DB migration scripts?  
- Provide a small Postman/OpenAPI spec or generate an `openapi.yaml` for the endpoints?  
- Harden CORS and production configuration with example env variables?

Tell me which of these you'd like and I'll implement it.
