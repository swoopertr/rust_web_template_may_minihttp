mod memory;
pub mod sql;

use std::fmt;
use std::sync::{Arc, OnceLock};

pub use memory::UserDb;

use crate::models::User;

static GLOBAL_DB: OnceLock<Arc<dyn UserRepository>> = OnceLock::new();

/// Persistence backend selected via [`DatabaseConfig::url`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbBackend {
    Memory,
    Sqlite,
    Postgres,
}

/// Database connection settings loaded from the environment.
#[derive(Debug, Clone)]
pub struct DatabaseConfig {
    pub url: String,
    pub seed: bool,
}

impl DatabaseConfig {
    pub fn load() -> Self {
        let url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "sqlite:data/app.db".to_string());
        let seed = std::env::var("DATABASE_SEED")
            .map(|v| v != "0" && !v.eq_ignore_ascii_case("false"))
            .unwrap_or(true);

        Self { url, seed }
    }

    pub fn backend(&self) -> DbBackend {
        if self.url == "memory" || self.url.starts_with("memory:") {
            DbBackend::Memory
        } else if self.url.starts_with("postgres:") || self.url.starts_with("postgresql:") {
            DbBackend::Postgres
        } else {
            DbBackend::Sqlite
        }
    }
}

#[derive(Debug)]
pub enum DbInitError {
    AlreadyInitialized,
    Backend(String),
}

impl fmt::Display for DbInitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyInitialized => write!(f, "user database already initialized"),
            Self::Backend(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for DbInitError {}

/// Trait abstraction for user storage backends.
///
/// Implement this trait to add a new database driver without touching handler code.
pub trait UserRepository: Send + Sync {
    fn list_users(&self, limit: usize, offset: usize) -> Vec<User>;
    fn count_users(&self) -> usize;
    fn get_user(&self, id: &str) -> Option<User>;
    fn create_user(&self, name: &str) -> User;
    fn update_user(&self, id: &str, name: Option<&str>) -> Option<User>;
    fn delete_user(&self, id: &str) -> bool;
}

/// Initialize the process-global user repository from configuration.
///
/// Call once at process startup (HTTP or gRPC binary) before handling requests.
pub fn init_user_db(config: &DatabaseConfig) -> Result<(), DbInitError> {
    let repo: Arc<dyn UserRepository> = match config.backend() {
        DbBackend::Memory => {
            let db = if config.seed {
                UserDb::new_seeded()
            } else {
                UserDb::new()
            };
            Arc::new(db)
        }
        DbBackend::Sqlite | DbBackend::Postgres => {
            let repo = sql::SqlUserRepository::connect(&config.url, config.seed)
                .map_err(DbInitError::Backend)?;
            Arc::new(repo)
        }
    };

    GLOBAL_DB
        .set(repo)
        .map_err(|_| DbInitError::AlreadyInitialized)?;

    log::info!(
        "user database initialized ({:?}, seed={})",
        config.backend(),
        config.seed
    );

    Ok(())
}

/// Returns the global user repository.
///
/// Panics if [`init_user_db`] has not been called yet.
pub fn get_user_db() -> &'static dyn UserRepository {
    GLOBAL_DB
        .get()
        .map(|repo| repo.as_ref())
        .expect("user database not initialized; call init_user_db() at startup")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_db_has_no_users() {
        let db = UserDb::new();
        assert!(db.list_users(10, 0).is_empty());
    }

    #[test]
    fn test_seeded_db_has_two_users() {
        let db = UserDb::new_seeded();
        let users = db.list_users(10, 0);
        assert_eq!(users.len(), 2);
    }

    #[test]
    fn test_create_and_get_user() {
        let db = UserDb::new();
        let user = db.create_user("Charlie");
        assert_eq!(user.name, "Charlie");
        let fetched = db.get_user(&user.id).unwrap();
        assert_eq!(fetched, user);
    }

    #[test]
    fn test_update_user() {
        let db = UserDb::new_seeded();
        let users = db.list_users(10, 0);
        let id = users[0].id.clone();

        let updated = db.update_user(&id, Some("Charlie")).unwrap();
        assert_eq!(updated.name, "Charlie");

        let unfound = db.update_user("999", Some("Nobody"));
        assert!(unfound.is_none());
    }

    #[test]
    fn test_delete_user() {
        let db = UserDb::new_seeded();
        let users = db.list_users(10, 0);
        let id = users[0].id.clone();

        assert!(db.delete_user(&id));
        assert!(!db.delete_user(&id));
        assert!(!db.delete_user("nonexistent"));
    }

    #[test]
    fn test_list_users_limit_offset() {
        let db = UserDb::new();
        for name in &["A", "B", "C", "D", "E"] {
            db.create_user(name);
        }

        assert_eq!(db.list_users(10, 0).len(), 5);
        assert_eq!(db.list_users(2, 0).len(), 2);
        assert_eq!(db.list_users(10, 2).len(), 3);
        assert_eq!(db.list_users(2, 3).len(), 2);
    }

    #[test]
    fn test_database_config_defaults_to_sqlite() {
        std::env::remove_var("DATABASE_URL");
        let cfg = DatabaseConfig::load();
        assert_eq!(cfg.backend(), DbBackend::Sqlite);
        assert_eq!(cfg.url, "sqlite:data/app.db");
    }

    #[test]
    fn test_database_config_detects_postgres() {
        let cfg = DatabaseConfig {
            url: "postgres://localhost/app".to_string(),
            seed: false,
        };
        assert_eq!(cfg.backend(), DbBackend::Postgres);
    }

    #[test]
    fn test_sqlite_repository_crud_operations() {
        let db = sql::SqlUserRepository::connect("sqlite::memory:", false)
            .expect("sqlite repository should connect");

        let user = db.create_user("Eve");
        assert_eq!(user.name, "Eve");
        assert_eq!(user.id, "1");

        let fetched = db.get_user(&user.id).unwrap();
        assert_eq!(fetched.name, "Eve");

        let updated = db.update_user(&user.id, Some("Eve Updated")).unwrap();
        assert_eq!(updated.name, "Eve Updated");

        assert_eq!(db.list_users(10, 0).len(), 1);
        assert_eq!(db.count_users(), 1);
        assert!(db.delete_user(&user.id));
        assert!(db.get_user(&user.id).is_none());
    }
}
