use rust_web_template_may_minihttp::db::{UserDb, UserRepository};

#[test]
fn test_user_db_crud_operations() {
    let db = UserDb::new();

    // 1. Initial list empty
    assert_eq!(db.list_users(10, 0).len(), 0);

    // 2. Create user
    let user1 = db.create_user("Charlie");
    assert_eq!(user1.id, "1");
    assert_eq!(user1.name, "Charlie");

    let user2 = db.create_user("Diana");
    assert_eq!(user2.id, "2");

    // 3. List users
    let list = db.list_users(10, 0);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].name, "Charlie");
    assert_eq!(list[1].name, "Diana");

    // 4. Get single user
    let fetched = db.get_user("1").unwrap();
    assert_eq!(fetched.name, "Charlie");

    // 5. Update user
    let updated = db.update_user("1", Some("Charlie Brown")).unwrap();
    assert_eq!(updated.name, "Charlie Brown");

    // 6. Delete user
    assert!(db.delete_user("1"));
    assert!(db.get_user("1").is_none());
    assert_eq!(db.list_users(10, 0).len(), 1);
}
