use sqlx::postgres::PgPoolOptions;

#[tokio::test]
async fn migrations_apply_and_are_idempotent() {
    let Ok(database_url) = std::env::var("DATABASE_URL") else {
        eprintln!("skipping migration test: DATABASE_URL is not set");
        return;
    };

    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .expect("connect to migration test database");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("fresh migration run succeeds");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("second migration run is idempotent");
}
