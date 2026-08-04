# Graph Report - rust_web_template_may_minihttp  (2026-08-01)

## Corpus Check
- 9 files · ~2,180 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 51 nodes · 60 edges · 10 communities detected
- Extraction: 88% EXTRACTED · 12% INFERRED · 0% AMBIGUOUS · INFERRED: 7 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- [[_COMMUNITY_Community 0|Community 0]]
- [[_COMMUNITY_Community 1|Community 1]]
- [[_COMMUNITY_Community 2|Community 2]]
- [[_COMMUNITY_Community 3|Community 3]]
- [[_COMMUNITY_Community 4|Community 4]]
- [[_COMMUNITY_Community 5|Community 5]]
- [[_COMMUNITY_Community 6|Community 6]]
- [[_COMMUNITY_Community 7|Community 7]]
- [[_COMMUNITY_Community 8|Community 8]]
- [[_COMMUNITY_Community 9|Community 9]]

## God Nodes (most connected - your core abstractions)
1. `send_json()` - 8 edges
2. `log_request()` - 7 edges
3. `Router` - 6 edges
4. `Logger` - 5 edges
5. `users_handler()` - 4 edges
6. `search_handler()` - 4 edges
7. `AppHandler` - 3 edges
8. `LoggedService<S>` - 3 edges
9. `user_detail_handler()` - 3 edges
10. `get_query_param()` - 3 edges

## Surprising Connections (you probably didn't know these)
- `users_handler()` --calls--> `get_query_param()`  [INFERRED]
  handlers/users.rs → handlers/mod.rs
- `users_handler()` --calls--> `send_json()`  [INFERRED]
  handlers/users.rs → handlers/mod.rs
- `user_detail_handler()` --calls--> `send_json()`  [INFERRED]
  handlers/users.rs → handlers/mod.rs
- `users_handler()` --calls--> `log_request()`  [INFERRED]
  handlers/users.rs → handlers/mod.rs
- `user_detail_handler()` --calls--> `log_request()`  [INFERRED]
  handlers/users.rs → handlers/mod.rs

## Communities (11 total, 6 thin omitted)

### Community 1 - "Community 1"
Cohesion: 0.29
Nodes (3): LoggedService, Logger, LogLevel

### Community 2 - "Community 2"
Cohesion: 0.29
Nodes (6): HealthCheck, NotFound, SearchResults, TimestampResponse, User, UserList

### Community 3 - "Community 3"
Cohesion: 0.6
Nodes (5): add_default_headers(), health_handler(), not_found(), send_json(), timestamp_handler()

### Community 5 - "Community 5"
Cohesion: 0.5
Nodes (4): index_handler(), log_request(), user_detail_handler(), users_handler()

## Knowledge Gaps
- **8 isolated node(s):** `LogLevel`, `LoggedService`, `UserList`, `User`, `SearchResults` (+3 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **6 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Logger` connect `Community 1` to `Community 0`?**
  _High betweenness centrality (0.049) - this node is a cross-community bridge._
- **Why does `send_json()` connect `Community 3` to `Community 8`, `Community 5`?**
  _High betweenness centrality (0.016) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `send_json()` (e.g. with `users_handler()` and `user_detail_handler()`) actually correct?**
  _`send_json()` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Are the 2 inferred relationships involving `log_request()` (e.g. with `users_handler()` and `user_detail_handler()`) actually correct?**
  _`log_request()` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Are the 3 inferred relationships involving `users_handler()` (e.g. with `log_request()` and `get_query_param()`) actually correct?**
  _`users_handler()` has 3 INFERRED edges - model-reasoned connections that need verification._
- **What connects `LogLevel`, `LoggedService`, `UserList` to the rest of the system?**
  _8 weakly-connected nodes found - possible documentation gaps or missing edges._