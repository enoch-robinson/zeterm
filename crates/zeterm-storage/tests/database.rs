use zeterm_storage::Database;

/// 测试数据库默认路径
#[test]
fn test_database_default_path() {
    let path = Database::default_db_path().expect("Failed to get default path");

    // 验证路径包含 zeterm 目录
    assert!(
        path.to_string_lossy().contains("zeterm"),
        "Default path should contain 'zeterm': {:?}",
        path
    );

    // 验证路径以 .db 结尾
    assert!(
        path.extension().and_then(|s| s.to_str()) == Some("db"),
        "Default path should end with .db: {:?}",
        path
    );
}

/// 集成测试：验证完整的数据库初始化流程
#[tokio::test]
async fn test_database_initialization_flow() {
    // 使用内存数据库
    let db = Database::new(std::path::PathBuf::from(":memory:"))
        .await
        .expect("Failed to create database");

    // 运行迁移
    db.init().await.expect("Failed to run migrations");

    // 验证数据库连接池可用
    let _pool = db.pool();

    // 数据库初始化成功即通过测试
    // 实际的 SQL 查询测试在 zeterm-storage crate 中进行
}
