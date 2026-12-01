use crate::configs::settings;
use sqlx::{PgPool, Pool, Postgres, postgres::PgPoolOptions};
use tokio::sync::OnceCell;

static DB: OnceCell<PgPool> = OnceCell::const_new();

pub async fn db_builder() -> Result<Pool<Postgres>, sqlx::Error> {
    const MAX_CONNECTIONS: u32 = 20;

    let result = PgPoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .connect(&settings().database_url)
        .await;

    match &result {
        Ok(pool) => tracing::info!("DB connected: {:?}", pool),
        Err(e) => tracing::error!("DB connection failed: {e}"),
    }

    result
}


pub async fn db() -> &'static PgPool {
    DB.get_or_init(|| async {
        db_builder().await.expect("failed to connect to Postgres")
    })
    .await
}


