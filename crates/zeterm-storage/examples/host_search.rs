//! Isolated repository benchmark. It measures lookup and decoding, not painting.
use std::time::Instant;
use zeterm_storage::{Database, HostRepository, SqliteHostRepository};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::new(dir.path().join("search.db")).await?;
    db.init().await?;
    sqlx::query(
        r#"
        WITH RECURSIVE seq(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM seq WHERE n<10000)
        INSERT INTO hosts (id,name,host,username,auth_config,group_name,tags,created_at,updated_at)
        SELECT n, printf('节点%05d',n), printf('node%05d.invalid',n), 'fixture',
               '{"type":"agent"}', printf('机房%03d', n%100),
               json_array(printf('区域%03d',n%100),printf('env_%05d',n)), 0, 0 FROM seq
    "#,
    )
    .execute(db.pool())
    .await?;
    let repo = SqliteHostRepository::new(db.pool().clone());
    assert_eq!(repo.count().await?, 10000);
    let mut samples = Vec::new();
    for i in 0..100 {
        let id = 1 + i * 97;
        let query = match i % 5 {
            0 => format!("节点{id:05}"),
            1 => format!("NODE{id:05}"),
            2 => format!("env_{id:05}"),
            3 => format!("区域{:03}", id % 100),
            _ => format!("机房{:03}", id % 100),
        };
        let start = Instant::now();
        let rows = repo.search(&query).await?;
        samples.push(start.elapsed().as_micros());
        let actual: Vec<_> = rows.into_iter().map(|h| h.id.unwrap().as_i64()).collect();
        let expected: Vec<_> = (1..=10000)
            .rev()
            .filter(|&n| {
                if i % 5 < 3 {
                    n == id
                } else {
                    n % 100 == id % 100
                }
            })
            .collect();
        assert_eq!(actual, expected);
    }
    println!("{}", serde_json::to_string(&samples)?);
    Ok(())
}
