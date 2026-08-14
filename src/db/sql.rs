use std::fmt;

use sqlx::any::{Any, AnyPoolOptions, AnyRow};
use sqlx::Pool;
use sqlx::Row;
use tokio::runtime::Runtime;

use crate::models::User;

use super::UserRepository;

/// The concrete SQL backend a [`SqlUserRepository`] is connected to, derived
/// from the connection URL. We detect this ourselves instead of relying on
/// `sqlx::any::AnyKind`, which is deprecated (and its variants are not exposed
/// for the `any` driver in this sqlx version).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SqlBackend {
    Sqlite,
    Postgres,
}

impl SqlBackend {
    fn from_url(url: &str) -> Self {
        if url.starts_with("postgres:") || url.starts_with("postgresql:") {
            SqlBackend::Postgres
        } else {
            SqlBackend::Sqlite
        }
    }
}

pub struct SqlUserRepository {
    pool: Pool<Any>,
    rt: Runtime,
    backend: SqlBackend,
}

impl fmt::Debug for SqlUserRepository {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqlUserRepository")
            .field("backend", &self.backend)
            .finish()
    }
}

impl SqlUserRepository {
    pub fn connect(url: &str, seed: bool) -> Result<Self, String> {
        ensure_sqlite_parent_dir(url)?;

        let backend = SqlBackend::from_url(url);

        let rt = Runtime::new().map_err(|e| format!("failed to create tokio runtime: {e}"))?;
        // The `any` driver needs concrete backend drivers registered before it can
        // connect. This is idempotent (guarded by a `Once`) so it's safe to call
        // per-repository.
        sqlx::any::install_default_drivers();

        let mut pool_opts = AnyPoolOptions::new();
        // In-memory SQLite databases are isolated per connection: each connection
        // in the pool would otherwise get its own private `:memory:` database,
        // making migrations and writes invisible to subsequent operations.
        // Restricting the pool to a single connection keeps them shared. File-based
        // and Postgres URLs do not need (and should not have) this restriction.
        if backend == SqlBackend::Sqlite && is_sqlite_memory_url(url) {
            pool_opts = pool_opts.max_connections(1);
        }

        let pool = rt
            .block_on(async { pool_opts.connect(url).await })
            .map_err(|e| format!("failed to connect to database: {e}"))?;

        rt.block_on(async { migrate(&pool, backend).await })
            .map_err(|e| format!("failed to migrate database: {e}"))?;

        if seed {
            rt.block_on(async { seed_if_empty(&pool).await })
                .map_err(|e| format!("failed to seed database: {e}"))?;
        }

        Ok(Self { pool, rt, backend })
    }

    fn block_on<F, T>(&self, fut: F) -> Result<T, String>
    where
        F: std::future::Future<Output = Result<T, sqlx::Error>>,
    {
        self.rt
            .block_on(fut)
            .map_err(|e| format!("database operation failed: {e}"))
    }
}

impl UserRepository for SqlUserRepository {
    fn list_users(&self, limit: usize, offset: usize) -> Vec<User> {
        self.block_on(async {
            let rows = sqlx::query(
                "SELECT id, name FROM users ORDER BY id ASC LIMIT ? OFFSET ?",
            )
            .bind(limit as i64)
            .bind(offset as i64)
            .fetch_all(&self.pool)
            .await?;

            Ok(rows.iter().map(row_to_user).collect())
        })
        .unwrap_or_else(|e| {
            log::error!("list_users: {e}");
            Vec::new()
        })
    }

    fn count_users(&self) -> usize {
        self.block_on(async {
            let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
                .fetch_one(&self.pool)
                .await?;
            Ok(count as usize)
        })
        .unwrap_or_else(|e| {
            log::error!("count_users: {e}");
            0
        })
    }

    fn get_user(&self, id: &str) -> Option<User> {
        let parsed_id = parse_id(id)?;
        self.block_on(async {
            let row = sqlx::query("SELECT id, name FROM users WHERE id = ?")
                .bind(parsed_id)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.as_ref().map(row_to_user))
        })
        .unwrap_or_else(|e| {
            log::error!("get_user: {e}");
            None
        })
    }

    fn create_user(&self, name: &str) -> User {
        self.block_on(async {
            let row = sqlx::query("INSERT INTO users (name) VALUES (?) RETURNING id, name")
                .bind(name)
                .fetch_one(&self.pool)
                .await?;
            Ok(row_to_user(&row))
        })
        .unwrap_or_else(|e| {
            log::error!("create_user: {e}");
            User {
                id: "0".to_string(),
                name: name.to_string(),
            }
        })
    }

    fn update_user(&self, id: &str, name: Option<&str>) -> Option<User> {
        let parsed_id = parse_id(id)?;
        self.block_on(async {
            let row = if let Some(new_name) = name {
                sqlx::query("UPDATE users SET name = ? WHERE id = ? RETURNING id, name")
                    .bind(new_name)
                    .bind(parsed_id)
                    .fetch_optional(&self.pool)
                    .await?
            } else {
                sqlx::query("SELECT id, name FROM users WHERE id = ?")
                    .bind(parsed_id)
                    .fetch_optional(&self.pool)
                    .await?
            };

            Ok(row.as_ref().map(row_to_user))
        })
        .unwrap_or_else(|e| {
            log::error!("update_user: {e}");
            None
        })
    }

    fn delete_user(&self, id: &str) -> bool {
        let Some(parsed_id) = parse_id(id) else {
            return false;
        };

        self.block_on(async {
            let result = sqlx::query("DELETE FROM users WHERE id = ?")
                .bind(parsed_id)
                .execute(&self.pool)
                .await?;
            Ok(result.rows_affected() > 0)
        })
        .unwrap_or_else(|e| {
            log::error!("delete_user: {e}");
            false
        })
    }
}

async fn migrate(pool: &Pool<Any>, backend: SqlBackend) -> Result<(), sqlx::Error> {
    match backend {
        SqlBackend::Sqlite => {
            sqlx::query(
                "CREATE TABLE IF NOT EXISTS users (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL
                )",
            )
            .execute(pool)
            .await?;
        }
        SqlBackend::Postgres => {
            sqlx::query(
                "CREATE TABLE IF NOT EXISTS users (
                    id BIGSERIAL PRIMARY KEY,
                    name TEXT NOT NULL
                )",
            )
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}

async fn seed_if_empty(pool: &Pool<Any>) -> Result<(), sqlx::Error> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?;

    if count == 0 {
        for name in ["Alice", "Bob"] {
            sqlx::query("INSERT INTO users (name) VALUES (?)")
                .bind(name)
                .execute(pool)
                .await?;
        }
    }

    Ok(())
}

fn row_to_user(row: &AnyRow) -> User {
    let id: i64 = row.get("id");
    User {
        id: id.to_string(),
        name: row.get("name"),
    }
}

fn parse_id(id: &str) -> Option<i64> {
    id.parse().ok()
}

fn is_sqlite_memory_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains(":memory:") || lower.contains("mode=memory")
}

fn ensure_sqlite_parent_dir(url: &str) -> Result<(), String> {
    let path = url
        .strip_prefix("sqlite:")
        .or_else(|| url.strip_prefix("sqlite://"))
        .unwrap_or(url);

    let path = path.split('?').next().unwrap_or(path);
    if path.is_empty() || path == ":memory:" {
        return Ok(());
    }

    if let Some(parent) = std::path::Path::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create database directory: {e}"))?;
        }
    }

    Ok(())
}
