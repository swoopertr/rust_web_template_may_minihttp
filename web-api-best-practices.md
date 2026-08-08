# Web API Best Practices

A practical guide to designing REST/web APIs, organized by area.

## Resource Design

- **Use nouns, not verbs**, for endpoints: `/users/123/orders`, not `/getUserOrders`
- **Use plural nouns consistently**: `/users`, not a mix of `/user` and `/users`
- **Nest resources sparingly** — one or two levels deep max (`/users/123/orders` is fine; `/users/123/orders/456/items/789/reviews` is not)
- Use query params for filtering, sorting, and searching: `/orders?status=shipped&sort=-created_at`

## HTTP Methods & Status Codes

- `GET` (read), `POST` (create), `PUT` (full replace), `PATCH` (partial update), `DELETE` (remove) — used per their actual semantics
- Return the right status codes:
  - `200` OK
  - `201` Created
  - `204` No Content
  - `400` Bad Request
  - `401` Unauthorized
  - `403` Forbidden
  - `404` Not Found
  - `409` Conflict
  - `422` Unprocessable Entity
  - `429` Too Many Requests
  - `500` Server Error
- Make `PUT` and `DELETE` **idempotent** — calling them twice shouldn't cause a different result the second time

## Versioning

- Version from day one: `/v1/users` (URI) or an `Accept`/custom header — URI versioning is simpler, header versioning is "purer" but less discoverable
- Never make breaking changes to a live version; ship a new version instead

## Request/Response Design

- Consistent, predictable JSON shape across endpoints (e.g., always wrap errors the same way)
- Use `camelCase` or `snake_case` consistently, not both
- Paginate collections (cursor-based scales better than offset-based for large datasets)
- Return meaningful error bodies:

```json
{
  "error": {
    "code": "invalid_email",
    "message": "The email address is not valid.",
    "field": "email"
  }
}
```

## Security

- **HTTPS everywhere**, no exceptions
- Authentication via OAuth 2.0 or API keys/JWTs, not custom-rolled schemes
- Validate and sanitize all input server-side — never trust the client
- Apply the principle of least privilege for scopes/permissions
- Rate-limit and throttle to prevent abuse; return `429` with a `Retry-After` header

## Performance & Reliability

- Support caching via `ETag` / `Cache-Control` headers
- Allow field selection (`?fields=id,name`) for large payloads if bandwidth matters
- Use compression (gzip/br)
- Design for graceful degradation and clear timeouts

## Documentation & Developer Experience

- Provide an OpenAPI/Swagger spec — it doubles as interactive docs and a contract for client codegen
- Include real request/response examples, not just schema definitions
- Communicate deprecations early with a clear sunset timeline

## Observability

- Log requests/responses (minus sensitive data) with correlation/request IDs
- Monitor latency, error rates, and usage patterns per endpoint
