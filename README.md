# rust_web_template_may_minihttp

A small Rust web API template using `may_minihttp`. Provides a minimal, well-structured example of routing, handlers, middleware, and a swap-friendly in-memory user repository.

## Features

- Simple router with exact, parameterized and prefix routes
- JSON request/response helpers and API error shapes (serde)
- In-memory `UserDb` implementing a `UserRepository` trait (easy to swap for a real DB)
- Example middleware: request `Logger` and a simple `RateLimiter`
- Basic endpoints: health, timestamp, search placeholder, and users CRUD

## Requirements

- Rust (stable, edition 2021)
- Cargo

## Build & Run

Clone the repo and run:

```sh
cargo build --release
cargo run --release
```

By default the server binds to `127.0.0.1:8080`. Change this by editing `ServerConfig::load()` or adding env-driven logic.

## Routes

The server exposes these routes (see `src/main.rs`):

- `GET /` — index
- `GET /health` — health check
- `OPTIONS /` (prefix) — preflight/CORS
- `GET /api/v1/users` — list users (`?limit=10&offset=0`)
- `POST /api/v1/users` — create user (JSON: `{ "name": "Alice" }`)
- `GET /api/v1/users/:id` — get user details
- `PUT /api/v1/users/:id` — update user (JSON: `{ "name": "New" }`)
- `DELETE /api/v1/users/:id` — delete user
- `GET /api/v1/search?q=...` — search placeholder
- `GET /api/v1/timestamp` — timestamp response

## Examples

Create a user:

```sh
curl -i -X POST http://127.0.0.1:8080/api/v1/users \
  -H 'Content-Type: application/json' \
  -d '{"name":"Eve"}'
```

List users:

```sh
curl http://127.0.0.1:8080/api/v1/users?limit=5&offset=0
```

Get a timestamp:

```sh
curl http://127.0.0.1:8080/api/v1/timestamp
```

## gRPC (Service-to-Service Internal Communication)

In addition to the HTTP edge API above, this service exposes a **gRPC server**
for internal, service-to-service communication between peers. gRPC runs over
HTTP/2 with protobuf payloads and is typically preferred for in-cluster traffic
where both endpoints are controlled by the same org.

The gRPC and HTTP layers share the same business logic via the library crate
(`crate::db::get_user_db`, `crate::models`), so there is a single source of
truth for user records. They run as **separate binaries** because `may_minihttp`
uses the `may` coroutine runtime while `tonic` (gRPC) uses `tokio`; the two
runtimes do not share an executor.

### Starting the gRPC server

```sh
cargo run --bin grpc_server            # default: 127.0.0.1:50051
GRPC_BIND_ADDR=127.0.0.1:50051 cargo run --bin grpc_server
```

### Proto definition

The contract lives in [`proto/internal.proto`](proto/internal.proto)
(`protoc` is provided automatically via the `protoc-bin-vendored` build
dependency, so no system protoc is required). It defines two services:

- `UserService` — `GetUser`, `ListUsers`, `CreateUser`, `UpdateUser`, `DeleteUser`
- `InternalService` — `HealthCheck`, `GetTimestamp`

### Calling a peer service (gRPC client)

`src/grpc/client.rs` provides `UserManagementClient` and `InternalClient`,
which translate between protobuf wire types and the shared `crate::models`
types so callers can use the same domain objects as the HTTP layer:

```rust,no_run
use rust_web_template_may_minihttp::grpc::client::UserManagementClient;
use rust_web_template_may_minihttp::grpc::proto;

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let mut client = UserManagementClient::connect("http://127.0.0.1:50051").await?;
let user = client.create_user("Alice").await?;
let fetched = client.get_user(&user.id).await?.unwrap();
assert_eq!(fetched.name, "Alice");
# Ok(())
# }
```

### Environment variables

| Variable        | Description                 | Default           |
|-----------------|-----------------------------|-------------------|
| `BIND_ADDR`     | HTTP edge bind address      | `127.0.0.1:8080`  |
| `GRPC_BIND_ADDR`| gRPC (internal) bind addr   | `127.0.0.1:50051`|
| `LOG_GLOBAL`    | `0` disables global logging | `1`               |
| `LOG_LEVEL`     | `debug`/`info`/`warn`       | `info`            |

## Tests

Run the test suite with:

```sh
cargo test
```

Tests cover the router, the in-memory DB, handler payload (de)serialization,
middleware utilities, and the gRPC service/client (in-process tonic server +
client round-trips).

## Extending / Production Notes

- Swap the in-memory storage by implementing the `UserRepository` trait in `src/db.rs` and replacing the initializer used by `get_user_db()`.
- Consider a more robust router or URL parameter parsing for complex apps.
- Improve CORS policy in `src/handlers/mod.rs::add_default_headers` for production.
- Add configuration from environment (bind address, logging) in `src/config.rs`.

## Code Layout

- `src/main.rs` — application entry and route registration
- `src/router.rs` — lightweight router implementation
- `src/handlers/` — request handlers and shared helpers
- `src/db.rs` — in-memory `UserDb` + `UserRepository` trait
- `src/middleware/mod.rs` — `Logger` + `RateLimiter`
- `src/models/mod.rs` — request/response models (serde)

## License

The project uses MIT/Apache-2.0 (see `LICENSE`).

---

If you want, I can also:

- Add examples to `examples/` or a small Postman/HTTPie collection
- Implement a `PostgresUserRepository` example
- Harden CORS and logging configuration

Happy to continue — tell me which next step you prefer.
# rust_web_template_may_minihttp

A boilerplate Rust web application using [may_minihttp](https://github.com/Xudong-Huang/may_minihttp).

## Overview

This project provides a starting template for building HTTP services with
[may_minihttp](https://github.com/Xudong-Huang/may_minihttp), a lightweight
HTTP server built on top of the [may](https://github.com/Xudong-Huang/may)
coroutine runtime.

## Project Structure

```
src/
├── main.rs          # Entry point — creates the server and binds to an address
├── lib.rs           # Library root — re-exports modules
├── config.rs        # Server configuration
├── handler.rs       # AppHandler implementing the HttpService trait
├── router.rs        # Route definitions — maps paths to handler functions
├── handlers/
│   ├── mod.rs       # Shared utilities (send_json, add_default_headers, get_query_param)
│   │                # General handlers (index, health, search, not_found)
│   └── users.rs     # User-specific handlers (users_handler, user_detail_handler)
├── middleware/      # (reserved for middleware)
└── models/
    └── mod.rs       # JSON response structs (#[derive(Serialize)])
```

Resource-specific handlers (e.g., users, posts) go in `src/handlers/`. Shared
utilities (`send_json`, `add_default_headers`, `get_query_param`) live in
`src/handlers/mod.rs` and are `pub(crate)` so handler files can use them via
`super::`.

To add a new resource (e.g., `/api/posts`):

1. Create `src/handlers/posts.rs` with handler functions
2. Add `pub mod posts;` in `src/handlers/mod.rs`
3. Import and register routes in `src/router.rs`
4. Add response models in `src/models/mod.rs`

## Usage

```bash
cargo run
```

The server starts on `127.0.0.1:8080` by default.

## Endpoints

| Method | Path                | Description             | Handler             |
|--------|---------------------|-------------------------|---------------------|
| GET    | /                   | Welcome message         | `index_handler`     |
| GET    | /health             | Health check            | `health_handler`    |
| GET    | /api/users          | List users (query params)| `users_handler`    |
| GET    | /api/users/:id      | Get user by ID          | `user_detail_handler`|
| GET    | /api/search?q=      | Search (query params)   | `search_handler`    |

## Adding New Endpoints

### 1. Define a response model (in `src/models/mod.rs`)

```rust
use serde::Serialize;

#[derive(Serialize)]
struct MyResponse {
    message: String,
}
```

### 2. Add a handler function (in `src/handlers/mod.rs`)

```rust
pub fn my_handler(_req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let resp = MyResponse {
        message: "Hello!".to_string(),
    };
    send_json(rsp, 200, "OK", &resp)?;
    Ok(())
}
```

### 3. Register the route (in `src/router.rs`)

```rust
use crate::handlers::my_handler;

// In handle():
"/api/my-endpoint" => my_handler(req, rsp),
```

### Extracting Path Parameters

For paths like `/api/users/:id`:

```rust
pub fn user_detail_handler(req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let parts: Vec<&str> = req.path().split('/').collect();
    let id = parts.get(3).copied().unwrap_or("unknown");
    // ...
}
```

### Extracting Query Parameters

```rust
let query = req.path().split('?').nth(1).unwrap_or("");
let q = get_query_param(query, "q").unwrap_or("");
```

## Middleware Architecture

The project implements a **multi-layered middleware system** with three levels:

### Layer 1: Global Middleware (`src/handler.rs`)

`AppHandler` wraps the `Router` and implements `HttpService`. This is the
**top-level middleware layer** where global logic (logging, auth, request IDs)
would be added. Currently the global logging hooks are commented out in favor
of the per-handler approach, but the structure is ready:

```rust
impl HttpService for AppHandler {
    fn call(&mut self, req, rsp) -> io::Result<()> {
        // Global middleware (before) — e.g., timing, auth
        // let start = Instant::now();

        let result = self.router.handle(req, rsp);

        // Global middleware (after) — e.g., log completion, add headers
        // log::info!("{} {} in {:?}", method, path, start.elapsed());

        result
    }
}
```

### Layer 2: Reusable Middleware (`src/middleware/mod.rs`)

The `Logger` struct is a **reusable middleware decorator** that can wrap any
`HttpService` using the `.wrap()` method. It provides structured logging with
configurable log levels:

```rust
use rust_web_template_may_minihttp::middleware::{Logger, LogLevel};

// Wrap any HttpService
let logger = Logger::new("global").with_level(LogLevel::Info);
let service = logger.wrap(some_service);
```

The `LoggedService<S>` wrapper implements `HttpService` and logs:
- Incoming requests (method, path, endpoint name)
- Completion status (OK/error) with elapsed duration

### Layer 3: Per-Handler Logging (`src/handlers/mod.rs`)

The `log_request()` function + `LogGuard` struct provide **per-handler logging**
for granular endpoint-specific logging. Uses the RAII pattern — the guard
automatically logs the completion time when it's dropped:

```rust
pub fn health_handler(_req: Request<'_, '_, '_>, rsp: &mut Response<'_>) -> HandlerResult {
    let _guard = log_request(&_req, "health");  // logs on entry
    // ... handler logic ...
    // ← guard drops here, logs completion time automatically
}
```

### Running with Logging

Use `RUST_LOG` environment variable to control output:

```bash
# Info level (global + per-handler completion)
RUST_LOG=info cargo run

# Debug level (includes per-handler incoming messages)
RUST_LOG=debug cargo run
```

### Current Logging Flow

```
Client → AppHandler → Router → Handler → (LogGuard) → AppHandler → Client
                       ↑
          [global] GET /health -> matched   (in AppHandler.call)
                         ↓
          Per-handler entry log               (in handler via log_request)
                         ↓
          Handler execution
                         ↓
          Per-handler completion log          (LogGuard::drop)
                         ↓
          [global] GET /health completed      (in AppHandler.call)
```

## Key Dependencies

- **may_minihttp** — HTTP server framework (git dependency for `HttpServerWithHeaders`)
- **may** — coroutine runtime
- **env_logger** — logging
- **serde** / **serde_json** — JSON serialization

## Configuration

The server uses `HttpServerWithHeaders<_, 64>` to support up to 64 HTTP headers
per request (the default `HttpServer` is limited to 16). Adjust the const generic
parameter as needed for your deployment environment.