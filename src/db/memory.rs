use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use crate::models::User;

use super::UserRepository;

/// In-memory user store. Useful for unit tests and local development without a DB file.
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

    fn count_users(&self) -> usize {
        self.users.read().unwrap().len()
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
