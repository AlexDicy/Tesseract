//! The core and the database together. Meaning is covered by the search quality test.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::{AssertSqlSafe, PgPool};
use tempfile::TempDir;
use tesseract_core::{
    Draft, Embedder, Embedding, Error, Record, RecordId, Result, Role, Storage, Tesseract, User,
    WorkspaceAccess,
};
use tesseract_storage::{PostgresStorage, SqliteStorage};
use url::Url;
use uuid::Uuid;

/// Finds everything equally similar, so that only words make a difference.
struct SameForAll {
    model: &'static str,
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
enum TestDatabase {
    Sqlite(TempDir),
    Postgres { server: PgPool, name: String },
}

impl TestDatabase {
    fn sqlite() -> Self {
        Self::Sqlite(tempfile::tempdir().unwrap())
    }

    async fn postgres() -> Self {
        let server = PgPool::connect(&postgres_url()).await.unwrap();
        let name = format!("test_{}", Uuid::now_v7().simple());
        let create = AssertSqlSafe(format!("CREATE DATABASE {name}"));
        sqlx::query(create).execute(&server).await.unwrap();
        Self::Postgres { server, name }
    }

    async fn open(&self, model: &'static str) -> Tesseract {
        Tesseract::new(self.storage().await, Arc::new(SameForAll { model }))
    }

    async fn storage(&self) -> Arc<dyn Storage> {
        match self {
            Self::Sqlite(directory) => {
                let path = directory.path().join("test.db");
                Arc::new(SqliteStorage::open(&path).await.unwrap())
            }
            Self::Postgres { name, .. } => {
                let mut url = Url::parse(&postgres_url()).unwrap();
                url.set_path(name);
                Arc::new(PostgresStorage::connect(url.as_str()).await.unwrap())
            }
        }
    }

    async fn remove(self) {
        if let Self::Postgres { server, name } = self {
            let drop = AssertSqlSafe(format!("DROP DATABASE {name} WITH (FORCE)"));
            sqlx::query(drop).execute(&server).await.unwrap();
        }
    }
}

fn postgres_url() -> String {
    std::env::var("TEST_POSTGRES_URL").expect("TEST_POSTGRES_URL is set")
}

macro_rules! test_on_each_database {
    ($($test:ident),+ $(,)?) => {
        mod sqlite {
            $(#[tokio::test]
            async fn $test() {
                super::$test(&super::TestDatabase::sqlite()).await;
            })+
        }

        mod postgres {
            $(#[tokio::test]
            #[ignore = "needs a PostgreSQL server at TEST_POSTGRES_URL"]
            async fn $test() {
                let database = super::TestDatabase::postgres().await;
                super::$test(&database).await;
                database.remove().await;
            })+
        }
    };
}

test_on_each_database!(
    workspaces_are_separate,
    roles_limit_what_a_member_can_do,
    words_follow_every_change,
    a_repeated_save_changes_nothing,
    a_new_model_gets_new_vectors,
    an_edited_record_gets_no_outdated_vector,
    refuses_what_it_should_not_store,
);

async fn user_with_workspace(tesseract: &Tesseract, name: &str) -> (User, WorkspaceAccess) {
    let user = tesseract.create_user(name).await.unwrap();
    let id = tesseract.workspaces(&user).await.unwrap()[0].workspace.id;
    let access = tesseract.open_workspace(&user, id).await.unwrap();
    (user, access)
}

fn note(text: &str) -> Draft {
    Draft { text: text.to_owned(), context: None }
}

async fn best(tesseract: &Tesseract, access: &WorkspaceAccess, question: &str) -> Record {
    let mut hits = tesseract.search(access, question, 1).await.unwrap();
    hits.pop().expect("a record").record
}

async fn workspaces_are_separate(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (ben_user, ben) = user_with_workspace(&tesseract, "Ben").await;
    let secret = tesseract.save(&ada, RecordId::generate(), note("Party on Friday")).await.unwrap();

    let opened = tesseract.open_workspace(&ben_user, ada.workspace().id).await;
    assert!(matches!(opened, Err(Error::NotFound(_))));

    assert!(tesseract.search(&ben, "party", 10).await.unwrap().is_empty());
    assert!(tesseract.recent(&ben, 10).await.unwrap().is_empty());
    let read = tesseract.record(&ben, secret.id).await;
    assert!(matches!(read, Err(Error::NotFound(_))));
    let changed = tesseract.update(&ben, secret.id, note("No party")).await;
    assert!(matches!(changed, Err(Error::NotFound(_))));
    let deleted = tesseract.delete(&ben, secret.id).await;
    assert!(matches!(deleted, Err(Error::NotFound(_))));

    assert_eq!(tesseract.record(&ada, secret.id).await.unwrap(), secret);
}

async fn roles_limit_what_a_member_can_do(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (ada_user, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (ben_user, _) = user_with_workspace(&tesseract, "Ben").await;
    let id = ada.workspace().id;
    let saved =
        tesseract.save(&ada, RecordId::generate(), note("Bins go out on Monday")).await.unwrap();

    tesseract.share_workspace(&ada, &ben_user, Role::Reader).await.unwrap();
    let reader = tesseract.open_workspace(&ben_user, id).await.unwrap();
    assert_eq!(best(&tesseract, &reader, "bins").await, saved);
    let written =
        tesseract.save(&reader, RecordId::generate(), note("Bins go out on Tuesday")).await;
    assert!(matches!(written, Err(Error::NotAllowed)));
    let deleted = tesseract.delete(&reader, saved.id).await;
    assert!(matches!(deleted, Err(Error::NotAllowed)));

    tesseract.share_workspace(&ada, &ben_user, Role::Editor).await.unwrap();
    let editor = tesseract.open_workspace(&ben_user, id).await.unwrap();
    tesseract.save(&editor, RecordId::generate(), note("Bins go out on Tuesday")).await.unwrap();
    let shared = tesseract.share_workspace(&editor, &ben_user, Role::Owner).await;
    assert!(matches!(shared, Err(Error::NotAllowed)));

    let demoted = tesseract.share_workspace(&ada, &ada_user, Role::Reader).await;
    assert!(matches!(demoted, Err(Error::Invalid(_))));
}

async fn words_follow_every_change(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let coffee = Draft {
        text: "The good espresso place".to_owned(),
        context: Some("Caffè near the station".to_owned()),
    };
    let coffee = tesseract.save(&access, RecordId::generate(), coffee).await.unwrap();
    let other = tesseract
        .save(&access, RecordId::generate(), note("Library card number 4711"))
        .await
        .unwrap();

    assert_eq!(best(&tesseract, &access, "CAFFE NOT \"near").await, coffee);
    assert_eq!(best(&tesseract, &access, "4711").await, other);

    let moved = tesseract.update(&access, coffee.id, note("Good tea place")).await.unwrap();
    assert_eq!(moved.created_at, coffee.created_at);
    assert_eq!(best(&tesseract, &access, "tea").await, moved);
    // The old word no longer counts, so the newest record comes first.
    assert_eq!(best(&tesseract, &access, "caffe").await, other);

    tesseract.delete(&access, coffee.id).await.unwrap();
    assert_eq!(best(&tesseract, &access, "tea").await, other);
}

async fn a_repeated_save_changes_nothing(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (_, ben) = user_with_workspace(&tesseract, "Ben").await;
    let id = RecordId::generate();

    let first = tesseract.save(&ada, id, note("Water the plants")).await.unwrap();
    let second = tesseract.save(&ada, id, note("Water the plants")).await.unwrap();
    assert_eq!(second, first);
    assert_eq!(tesseract.recent(&ada, 10).await.unwrap(), [first]);

    let elsewhere = tesseract.save(&ben, id, note("Water the plants")).await;
    assert!(matches!(elsewhere, Err(Error::AlreadyExists(_))));
}

async fn a_new_model_gets_new_vectors(database: &TestDatabase) {
    let old = database.open("old").await;
    let (_, access) = user_with_workspace(&old, "Ada").await;
    old.save(&access, RecordId::generate(), note("Spare fuses are in the hall")).await.unwrap();
    // No word in common, so only a vector can find the note.
    let finds = async |tesseract: &Tesseract| {
        !tesseract.search(&access, "electricity", 1).await.unwrap().is_empty()
    };

    let new = database.open("new").await;
    assert!(finds(&old).await && !finds(&new).await);
    assert_eq!(new.refresh_embeddings().await.unwrap(), 1);
    assert!(finds(&new).await && !finds(&old).await);
    assert_eq!(new.refresh_embeddings().await.unwrap(), 0);
}

async fn an_edited_record_gets_no_outdated_vector(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let before = tesseract.save(&access, RecordId::generate(), note("Blue paint")).await.unwrap();
    let after = tesseract.update(&access, before.id, note("Red paint")).await.unwrap();

    let storage = database.storage().await;
    let embedding = Embedding { model: "new", vector: &[1.0, 0.0] };
    storage.set_embedding(&before, embedding).await.unwrap();
    assert_eq!(storage.records_without_embedding("new", 10).await.unwrap(), [after]);
}

async fn refuses_what_it_should_not_store(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;

    let phrase = Draft { text: "Backup".to_owned(), context: Some("abandon ".repeat(12)) };
    let saved = tesseract.save(&access, RecordId::generate(), phrase).await;
    assert!(matches!(saved, Err(Error::ContainsSecret(_))));
    let saved = tesseract.save(&access, RecordId::generate(), note("  ")).await;
    assert!(matches!(saved, Err(Error::Invalid(_))));
    assert!(tesseract.recent(&access, 10).await.unwrap().is_empty());

    let duplicate = tesseract.create_user("ADA").await;
    assert!(matches!(duplicate, Err(Error::AlreadyExists(_))));
}
