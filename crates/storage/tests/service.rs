//! The core and the database together. Meaning is covered by the search quality test.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use tempfile::TempDir;
use tesseract_core::{
    Draft, Embedder, Error, Record, Result, Role, Tesseract, User, WorkspaceAccess,
};
use tesseract_storage::SqliteStorage;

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

async fn open(directory: &Path, model: &'static str) -> Tesseract {
    let storage = SqliteStorage::open(&directory.join("test.db")).await.unwrap();
    Tesseract::new(Arc::new(storage), Arc::new(SameForAll { model }))
}

async fn start() -> (TempDir, Tesseract) {
    let directory = tempfile::tempdir().unwrap();
    let tesseract = open(directory.path(), "test").await;
    (directory, tesseract)
}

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

#[tokio::test]
async fn workspaces_are_separate() {
    let (_directory, tesseract) = start().await;
    let (_, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (ben_user, ben) = user_with_workspace(&tesseract, "Ben").await;
    let secret = tesseract.save(&ada, note("Party on Friday")).await.unwrap();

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

#[tokio::test]
async fn roles_limit_what_a_member_can_do() {
    let (_directory, tesseract) = start().await;
    let (ada_user, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (ben_user, _) = user_with_workspace(&tesseract, "Ben").await;
    let id = ada.workspace().id;
    let saved = tesseract.save(&ada, note("Bins go out on Monday")).await.unwrap();

    tesseract.share_workspace(&ada, &ben_user, Role::Reader).await.unwrap();
    let reader = tesseract.open_workspace(&ben_user, id).await.unwrap();
    assert_eq!(best(&tesseract, &reader, "bins").await, saved);
    let written = tesseract.save(&reader, note("Bins go out on Tuesday")).await;
    assert!(matches!(written, Err(Error::NotAllowed)));
    let deleted = tesseract.delete(&reader, saved.id).await;
    assert!(matches!(deleted, Err(Error::NotAllowed)));

    tesseract.share_workspace(&ada, &ben_user, Role::Editor).await.unwrap();
    let editor = tesseract.open_workspace(&ben_user, id).await.unwrap();
    tesseract.save(&editor, note("Bins go out on Tuesday")).await.unwrap();
    let shared = tesseract.share_workspace(&editor, &ben_user, Role::Owner).await;
    assert!(matches!(shared, Err(Error::NotAllowed)));

    let demoted = tesseract.share_workspace(&ada, &ada_user, Role::Reader).await;
    assert!(matches!(demoted, Err(Error::Invalid(_))));
}

#[tokio::test]
async fn words_follow_every_change() {
    let (_directory, tesseract) = start().await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let coffee = Draft {
        text: "The good espresso place".to_owned(),
        context: Some("Caffè near the station".to_owned()),
    };
    let coffee = tesseract.save(&access, coffee).await.unwrap();
    let other = tesseract.save(&access, note("Library card number 4711")).await.unwrap();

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

#[tokio::test]
async fn a_new_model_gets_new_vectors() {
    let (directory, old) = start().await;
    let (user, access) = user_with_workspace(&old, "Ada").await;
    old.save(&access, note("Spare fuses are in the hall")).await.unwrap();
    assert_eq!(old.refresh_embeddings().await.unwrap(), 0);

    let new = open(directory.path(), "better").await;
    let access = new.open_workspace(&user, access.workspace().id).await.unwrap();
    assert!(new.search(&access, "electricity", 1).await.unwrap().is_empty());
    assert_eq!(new.refresh_embeddings().await.unwrap(), 1);
    assert_eq!(new.search(&access, "electricity", 1).await.unwrap().len(), 1);
}

#[tokio::test]
async fn refuses_what_it_should_not_store() {
    let (_directory, tesseract) = start().await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;

    let phrase = Draft { text: "Backup".to_owned(), context: Some("abandon ".repeat(12)) };
    let saved = tesseract.save(&access, phrase).await;
    assert!(matches!(saved, Err(Error::ContainsSecret(_))));
    let saved = tesseract.save(&access, note("  ")).await;
    assert!(matches!(saved, Err(Error::Invalid(_))));
    assert!(tesseract.recent(&access, 10).await.unwrap().is_empty());

    let duplicate = tesseract.create_user("ADA").await;
    assert!(matches!(duplicate, Err(Error::AlreadyExists(_))));
}
