# rust_web_template_may_minihttp

A Rust **HTTP edge / API gateway** template built on [`may_minihttp`](https://github.com/Xudong-Huang/may_minihttp).

The edge receives traffic from a load balancer, serves public endpoints, and
**forwards** domain requests to inner microservices over **gRPC** (`tonic`). The
gRPC **server** implementations live in *separate* microservice projects — this
crate ships only the protobuf contract, the gRPC **client** hub, and the HTTP
edge.

## Architecture

- **HTTP edge** (`src/main.rs`, `may_minihttp`): single `src/main.rs` binary
  runs the edge HTTP server on the `may` coroutine runtime.
- **gRPC client** (`src/grpc/hub.rs`, `tonic`/tokio): the edge proxies to
  upstream inner microservices. Because `may_minihttp` uses the `may` runtime
  while `tonic` runs on `tokio`, `GrpcClientHub` owns a private multi-thread
  tokio runtime and exposes **synchronous** methods so regular `may` handlers
  can drive outbound gRPC via `Runtime::block_on`. The upstream channel is
  created lazily, so the edge boots even when upstream microservices are not yet
  up — individual RPC failures surface to the caller.
- **Inner microservices (separate projects):** implement the gRPC server side
  from the shared `proto/internal.proto` contract and serve the real `UserService`
  / `InternalService`. They typically reuse the shared `UserRepository`
  trait + implementations in `src/db/` (in-memory `UserDb`, or a `SqlUserRepository`
  backed by sqlx).

```
                    ┌──────────────────────┐
   load balancer → │  this edge (may)     │  HTTP /api/v1/*
                    │  src/main.rs         │
                    │  ┌──────────────┐    │
                    │  │ HTTP handlers│    │ gRPC (tonic, tokio runtime
                    │  │ (may coroutine)│    │  owned by GrpcClientHub)
                    │  └──────┬───────┘    │
                    │         │ forward    │
                    └─────────┼────────────┘
                              ↓ http://127.0.0.1:50051
                    ┌──────────────────────┐
                    │  UserService        │  inner microservice (separate project)
                    │  gRPC server        │
                    └──────────────────────┘
```

## Features

- `may_minihttp` HTTP server with up to 64 headers per request
- Lightweight router: exact, parameterized (`:id` / `{id}`) and prefix routes, plus a fallback handler
- JSON request/response helpers and a structured API error shape (serde)
- Per-request IDs + layered logging (global middleware, per-handler RAII guards, and a reusable `Logger` decorator)
- Reusable `RateLimiter` middleware
- CORS preflight + permissive default headers (harden for production — see below)
- Gateway proxying: user endpoints forward to the inner `UserService` gRPC microservice via `GrpcClientHub`
- gRPC client with lazy connect + auto-reconnect to upstream services
- Shared `UserRepository` trait + in-memory and SQL (sqlx `any` driver) backends (reused by inner-service projects)
- Protobuf contract compiled at build time via a vendored `protoc` (no system dependency)

## Requirements

- Rust stable (edition 2021)
- Cargo

## Build & Run

```sh
cargo build --release
cargo run --release
```

By default the edge binds to `127.0.0.1:8080` and forwards user requests to an
inner `UserService` at `http://127.0.0.1:50051` (env `USER_SERVICE_ADDR`).
Start an inner-service project that implements `UserService` first, then run the edge:

```sh
USER_SERVICE_ADDR=http://127.0.0.1:50051 BIND_ADDR=0.0.0.0:8080 cargo run --release
```

## Routes

| Method | Path | Description | Proxies to |
|--------|------|-------------|------------|
| GET | `/` | Welcome message | — |
| GET | `/health` | Liveness probe | — |
| OPTIONS | `/` (prefix) | CORS preflight | — |
| GET | `/api/v1/users?limit=..&offset=..` | List users | `UserService.ListUsers` |
| POST | `/api/v1/users` | Create user | `UserService.CreateUser` |
| GET | `/api/v1/users/:id` | Get user | `UserService.GetUser` |
| PUT | `/api/v1/users/:id` | Update user | `UserService.UpdateUser` |
| DELETE | `/api/v1/users/:id` | Delete user | `UserService.DeleteUser` |
| GET | `/api/v1/search?q=..` | Search (placeholder) | — |
| GET | `/api/v1/timestamp` | Unix timestamp | — |

Upstream failures are mapped to HTTP: `NOT_FOUND → 404`, `INVALID_ARGUMENT → 400`,
`ALREADY_EXISTS → 409`, `PERMISSION_DENIED → 403`, `UNAUTHENTICATED → 401`, and
any other gRPC status → `502 Bad Gateway` (so clients can distinguish an upstream
outage from a client error).

## Examples

```sh
# Create a user (forwarded to the inner UserService)
curl -i -X POST http://127.0.0.1:8080/api/v1/users \
  -H 'Content-Type: application/json' \
  -d '{"name":"Eve"}'

# List users
curl http://127.0.0.1:8080/api/v1/users?limit=5&offset=0

# Get a timestamp
curl http://127.0.0.1:8080/api/v1/timestamp
```

## gRPC client (outbound, to inner microservices)

`src/grpc/hub.rs` exposes the process-wide [`GrpcClientHub`]. It is initialized
once at startup and accessed via `get()`:

```rust,no_run
use rust_web_template_may_minihttp::grpc::hub::{self, GrpcClientHub};

// in main(), before serving:
hub::init("http://127.0.0.1:50051").unwrap();

// from a may handler, the hub blocks the current coroutine on the call:
let users = hub::get().list_users(100, 0).expect("upstream call succeeded");
```

The proto contract lives in [`proto/internal.proto`](proto/internal.proto) and
defines both `UserService` (user CRUD) and `InternalService` (health/timestamp).
`protoc` is provided automatically via the `protoc-bin-vendored` build
dependency, so no system `protoc` is required.

## Environment variables

| Variable | Description | Default |
|----------|-------------|---------|
| `BIND_ADDR` | HTTP edge bind address | `127.0.0.1:8080` |
| `USER_SERVICE_ADDR` | Upstream inner `UserService` gRPC target | `http://127.0.0.1:50051` |
| `LOG_GLOBAL` | `0` disables global request logging | `1` |
| `LOG_LEVEL` | `debug`/`info`/`warn` | `info` |

## Tests

```sh
cargo test
```

Tests cover the router, the in-memory SQL repository, handler payload
(de)serialization, middleware utilities, and the gRPC client hub against an
in-process `tonic` server (the proto's server traits implemented over a shared
`UserDb` — test-only, not shipped as a binary).

## Code Layout

- `src/main.rs` — bootstrap and route registration (HTTP edge)
- `src/handler.rs` — top-level `HttpService` middleware (global logging)
- `src/router.rs` — router implementation and tests
- `src/handlers/` — proxy handlers (`users.rs`) and shared utilities (`mod.rs`)
- `src/models/mod.rs` — serde domain + API response/error types
- `src/middleware/mod.rs` — `Logger` decorator and `RateLimiter`
- `src/grpc/hub.rs` — `GrpcClientHub` + global init/get + status→HTTP mapping
- `src/grpc/proto.rs` — `tonic::include_proto!` re-export of generated types
- `src/grpc/mod.rs` — gRPC client module
- `src/db/` — `UserRepository` trait + `UserDb` (in-memory) + `SqlUserRepository` (sqlx)
- `src/config.rs` — `ServerConfig` (edge bind + upstream address)
- `build.rs` / `proto/internal.proto` — protobuf compilation (vendored protoc)

## Extending / Production Notes

- **Add an upstream microservice:** extend `proto/internal.proto`, rebuild (build.rs
  auto-recompiles), add sync methods to `GrpcClientHub`, and add proxy handlers.
  Implement the gRPC server in the separate microservice project against the same proto.
- **Share storage backends:** implement `UserRepository` on a new type (e.g.
  `PostgresUserRepository`) in your inner-service project; the trait is part of
  this shared library.
- **Harden CORS** in `src/handlers/mod.rs::add_default_headers` instead of `*`.
- **Add auth:** an `HttpService` middleware that validates tokens/headers before
  the router, and propagate request IDs across the HTTP→gRPC boundary.
- **Add a `/metrics` endpoint** (Prometheus) and switch `log`/`env_logger` to
  `tracing` + OpenTelemetry for distributed tracing across services.
- **Graceful shutdown** of the HTTP server on `SIGINT`/`SIGTERM` (currently
  `handle.join()` blocks indefinitely) so orchestrators can terminate pods cleanly.

## License

MIT/Apache-2.0 (see `LICENSE`).
