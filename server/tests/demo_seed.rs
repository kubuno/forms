//! Demo mode: the sample form is created once per user, with fake responses.

use kubuno_db::params;
use kubuno_forms::services::demo;
use kubuno_forms::SCHEMA;
use uuid::Uuid;

#[tokio::test]
async fn sample_form_is_seeded_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let settings = kubuno_db::DbSettings {
        engine: "sqlite".into(),
        url: None,
        host: None,
        port: None,
        user: None,
        password: None,
        database: None,
        path: Some(dir.path().to_string_lossy().into_owned()),
        max_connections: 4,
        min_connections: 0,
        connect_timeout: std::time::Duration::from_secs(10),
        run_migrations: true,
        schema_prefix: None,
    };
    let pool = kubuno_db::connect(&settings, SCHEMA).await.expect("connect");
    kubuno_db::migrations!("./migrations/postgres", "./migrations/mysql", "./migrations/sqlite")
        .run(&pool, SCHEMA)
        .await
        .expect("migrations");

    let owner = Uuid::new_v4();
    demo::ensure_sample_form(&pool, owner).await.expect("seed");
    demo::ensure_sample_form(&pool, owner).await.expect("seed again");

    let forms: i64 = pool
        .fetch_scalar("SELECT COUNT(*) FROM forms.forms WHERE owner_id = $1", params![owner])
        .await
        .expect("count forms");
    assert_eq!(forms, 1);
    let questions: i64 = pool
        .fetch_scalar("SELECT COUNT(*) FROM forms.questions", params![])
        .await
        .expect("count questions");
    assert_eq!(questions, 3);
    let responses: i64 = pool
        .fetch_scalar("SELECT COUNT(*) FROM forms.responses", params![])
        .await
        .expect("count responses");
    assert_eq!(responses, 5);
}
