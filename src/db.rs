use crate::models::User;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

/// Trait abstraction for user storage backends.
///
/// Implement this trait to swap the in-memory `UserDb` for a real database
/// (PostgreSQL, SQLite, etc.) without touching handler code.
///
/// # Example: Custom Repository
///
/// ```no_run
/// use may_minihttp::models::{User, UserRepository};
///
/// struct PostgresUserRepository { /* ... */ }
///
/// impl UserRepository for PostgresUserRepository {
///     fn list_users(&self, limit: usize, offset: usize) -> Vec<User> { todo!() }
///     fn get_user(&self, id: &str) -> Option<User> { todo!() }
///     fn create_user(&self, name: &str) -> User { todo!() }
///     fn update_user(&self, id: &str, name: Option<&str>) -> Option<User> { todo!() }
///     fn delete_user(&self, id: &str) -> bool { todo!() }
/// }
/// ```
pub trait UserRepository: Send + Sync {
    /// Return up to `limit` users, skipping the first `offset`.
    fn list_users(&self, limit: usize, offset: usize) -> Vec<User>;

    /// Fetch a single user by ID.
    fn get_user(&self, id: &str) -> Option<User>;

    /// Create a new user, returning the inserted record.
    fn create_user(&self, name: &str) -> User;

    /// Update a user's name (if `Some`). Returns the updated record or `None`
    /// if the user doesn't exist.
    fn update_user(&self, id: &str, name: Option<&str>) -> Option<User>;

    /// Delete a user by ID. Returns `true` if a user was deleted.
    fn delete_user(&self, id: &str) -> bool;
}

#[derive(Clone, Debug)]
pub struct UserDb {
    users: Arc<RwLock<HashMap<String, User>>>,
    next_id: Arc<AtomicU64>,
}

impl Default for UserDb {
    fn default() -> Self {
        Self::new()
    }
}

impl UserDb {
    pub fn new() -> Self {
        Self {
            users: Arc::new(RwLock::new(HashMap::new())),
            next_id: Arc::new(AtomicU64::new(1)),
        }
    }

    pub fn new_seeded() -> Self {
        let db = Self::new();
        db.create_user("Alice");
        db.create_user("Bob");
        db
    }
}

impl UserRepository for UserDb {
    fn list_users(&self, limit: usize, offset: usize) -> Vec<User> {
        let guard = self.users.read().unwrap();
        let mut list: Vec<User> = guard.values().cloned().collect();
        list.sort_by(|a, b| {
            let a_num: u64 = a.id.parse().unwrap_or(0);
            let b_num: u64 = b.id.parse().unwrap_or(0);
            a_num.cmp(&b_num)
        });
        list.into_iter().skip(offset).take(limit).collect()
    }

    fn get_user(&self, id: &str) -> Option<User> {
        let guard = self.users.read().unwrap();
        guard.get(id).cloned()
    }

    fn create_user(&self, name: &str) -> User {
        let id_num = self.next_id.fetch_add(1, Ordering::Relaxed);
        let id = id_num.to_string();
        let user = User {
            id: id.clone(),
            name: name.to_string(),
        };
        let mut guard = self.users.write().unwrap();
        guard.insert(id.clone(), user.clone());
        user
    }

    fn update_user(&self, id: &str, name: Option<&str>) -> Option<User> {
        let mut guard = self.users.write().unwrap();
        if let Some(user) = guard.get_mut(id) {
            if let Some(new_name) = name {
                user.name = new_name.to_string();
            }
            Some(user.clone())
        } else {
            None
        }
    }

    fn delete_user(&self, id: &str) -> bool {
        let mut guard = self.users.write().unwrap();
        guard.remove(id).is_some()
    }
}

static GLOBAL_DB: OnceLock<UserDb> = OnceLock::new();

/// Returns the global `UserRepository` instance, seeded with default data.
///
/// To swap in a custom repository, replace `UserDb::new_seeded()` in
/// [`GLOBAL_DB`]`'s initializer with your own type that implements
/// [`UserRepository`].
pub fn get_user_db() -> &'static dyn UserRepository {
    GLOBAL_DB.get_or_init(UserDb::new_seeded)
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
    fn test_get_user_db_returns_trait_object() {
        let db = get_user_db();
        // Should be seeded with Alice and Bob
        assert_eq!(db.list_users(10, 0).len(), 2);
    }
}
