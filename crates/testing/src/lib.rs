//! For tests that need a database. Meaning is covered by the search quality test instead.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::{AssertSqlSafe, PgPool};
use tempfile::TempDir;
use tesseract_core::{
    Embedder, Error, PhotoEmbedder, Pixels, Result, Storage, Tesseract, TextLine, TextReader,
};
use tesseract_photos::PhotoFolder;
use tesseract_storage::{PostgresStorage, SqliteStorage};
use tesseract_transfer::Transfers;
use url::Url;
use uuid::Uuid;

/// The smallest possible photo.
pub const PHOTO: &[u8] = include_bytes!("photo.png");
/// A photo of a barcode that says `SN-4711-AB1234`.
pub const LABEL: &[u8] = include_bytes!("label.png");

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

    fn min_score(&self) -> f32 {
        0.25
    }

    fn min_note_score(&self) -> f32 {
        0.35
    }
}

/// Finds only [`LABEL`], and only for questions with "striped".
struct FindsStripes;

#[async_trait]
impl PhotoEmbedder for FindsStripes {
    fn model(&self) -> &str {
        "stripes"
    }

    async fn prepare(&self) -> Result<()> {
        Ok(())
    }

    async fn embed_photo(&self, photo: Vec<u8>) -> Result<Vec<f32>> {
        let photo = image::load_from_memory(&photo).map_err(Error::model)?;
        Ok(if photo.width() > 1 { vec![1.0, 0.0] } else { vec![0.0, 1.0] })
    }

    async fn embed_question(&self, question: &str) -> Result<Vec<f32>> {
        Ok(if question.contains("striped") { vec![1.0, 0.0] } else { vec![-1.0, 0.0] })
    }

    fn bonus(&self, similarity: f32) -> f32 {
        similarity.max(0.0)
    }
}

/// Reads the same label in every photo.
struct SameSerialNumber;

impl TextReader for SameSerialNumber {
    fn prepare(&self) -> Result<()> {
        Ok(())
    }

    fn read(&self, _: Pixels<'_>) -> Result<Vec<TextLine>> {
        let text = "Serial No. 0815-XY".to_owned();
        Ok(vec![TextLine { text, center: (0.0, 0.0), width: 90.0, height: 10.0, angle: 0.0 }])
    }
}

/// An empty database and photo folder, removed after the test.
pub struct TestDatabase {
    directory: TempDir,
    /// Instead of SQLite in the directory.
    postgres: Option<PostgresDatabase>,
}

struct PostgresDatabase {
    server: PgPool,
    name: String,
}

impl TestDatabase {
    pub fn sqlite() -> Self {
        Self { directory: tempfile::tempdir().unwrap(), postgres: None }
    }

    pub async fn postgres() -> Self {
        let server = PgPool::connect(&postgres_url()).await.unwrap();
        let name = format!("test_{}", Uuid::now_v7().simple());
        let create = AssertSqlSafe(format!("CREATE DATABASE {name}"));
        sqlx::query(create).execute(&server).await.unwrap();
        Self { postgres: Some(PostgresDatabase { server, name }), ..Self::sqlite() }
    }

    pub async fn open(&self, model: &'static str) -> Tesseract {
        self.open_with(SameForAll { model }, Vec::new()).await
    }

    pub async fn open_with(
        &self,
        chosen: impl Embedder + 'static,
        others: Vec<Box<dyn Embedder>>,
    ) -> Tesseract {
        let photos = self.directory.path().join("photos");
        let photos = PhotoFolder::new(photos, Arc::new(SameSerialNumber));
        let storage = self.storage().await;
        let photo_model = Some(Arc::new(FindsStripes) as _);
        Tesseract::open(storage, Box::new(chosen), others, photo_model, Arc::new(photos))
            .await
            .unwrap()
    }

    pub fn transfers(&self, tesseract: &Tesseract) -> Transfers {
        Transfers::open(tesseract.clone(), &self.directory.path().join("transfers")).unwrap()
    }

    pub async fn storage(&self) -> Arc<dyn Storage> {
        match &self.postgres {
            None => Arc::new(self.sqlite_storage().await),
            Some(_) => Arc::new(self.postgres_storage().await),
        }
    }

    pub async fn sqlite_storage(&self) -> SqliteStorage {
        let directory = self.directory.path();
        SqliteStorage::open(&directory.join("test.db"), directory).await.unwrap()
    }

    pub async fn postgres_storage(&self) -> PostgresStorage {
        let mut url = Url::parse(&postgres_url()).unwrap();
        url.set_path(&self.postgres.as_ref().unwrap().name);
        PostgresStorage::connect(url.as_str()).await.unwrap()
    }

    pub async fn remove(self) {
        if let Some(PostgresDatabase { server, name }) = self.postgres {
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
