//! For tests that need a database. Meaning is covered by the search quality test instead.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::{AssertSqlSafe, PgPool};
use tempfile::TempDir;
use tesseract_core::{Embedder, Result, Storage, Tesseract};
use tesseract_storage::{PostgresStorage, SqliteStorage};
use url::Url;
use uuid::Uuid;

/// Finds everything equally similar, so that only words make a difference.
pub struct SameForAll {
    pub model: &'static str,
}

#[async_trait]
impl Embedder for SameForAll {
    fn model(&self) -> &str {
        self.model
    }

    async fn embed_record(&self, _: &str) -> Result<Vec<f32>> {
        Ok(vec![1.0, 0.0])
    }

    async fn embed_question(&self, _: &str) -> Result<Vec<f32>> {
        Ok(vec![1.0, 0.0])
    }
}

/// An empty database, removed after the test.
pub enum TestDatabase {
    Sqlite(TempDir),
    Postgres { server: PgPool, name: String },
}

impl TestDatabase {
    pub fn sqlite() -> Self {
        Self::Sqlite(tempfile::tempdir().unwrap())
    }

    pub async fn postgres() -> Self {
        let server = PgPool::connect(&postgres_url()).await.unwrap();
        let name = format!("test_{}", Uuid::now_v7().simple());
        let create = AssertSqlSafe(format!("CREATE DATABASE {name}"));
        sqlx::query(create).execute(&server).await.unwrap();
        Self::Postgres { server, name }
    }

    pub async fn open(&self, model: &'static str) -> Tesseract {
        Tesseract::new(self.storage().await, Arc::new(SameForAll { model }))
    }

    pub async fn storage(&self) -> Arc<dyn Storage> {
        match self {
            Self::Sqlite(directory) => {
                let path = directory.path().join("test.db");
                Arc::new(SqliteStorage::open(&path, directory.path()).await.unwrap())
            }
            Self::Postgres { name, .. } => {
                let mut url = Url::parse(&postgres_url()).unwrap();
                url.set_path(name);
                Arc::new(PostgresStorage::connect(url.as_str()).await.unwrap())
            }
        }
    }

    pub async fn remove(self) {
        if let Self::Postgres { server, name } = self {
            let drop = AssertSqlSafe(format!("DROP DATABASE {name} WITH (FORCE)"));
            sqlx::query(drop).execute(&server).await.unwrap();
        }
    }
}

fn postgres_url() -> String {
    std::env::var("TEST_POSTGRES_URL").expect("TEST_POSTGRES_URL is set")
}

/// Runs each test, which takes a [`TestDatabase`], on both databases.
#[macro_export]
macro_rules! test_on_each_database {
    ($($test:ident),+ $(,)?) => {
        mod sqlite {
            $(#[tokio::test]
            async fn $test() {
                super::$test(&$crate::TestDatabase::sqlite()).await;
            })+
        }

        mod postgres {
            $(#[tokio::test]
            #[ignore = "needs a PostgreSQL server at TEST_POSTGRES_URL"]
            async fn $test() {
                let database = $crate::TestDatabase::postgres().await;
                super::$test(&database).await;
                database.remove().await;
            })+
        }
    };
}
