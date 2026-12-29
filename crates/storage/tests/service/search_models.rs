use std::collections::HashMap;
use std::pin::pin;
use std::slice;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use async_trait::async_trait;
use tesseract_core::{Embedder, Embedding, RecordId, Result, Tesseract, WorkspaceAccess};
use tesseract_testing::{SameForAll, TestDatabase, test_on_each_database};
use tokio::sync::Semaphore;
use tokio::time::timeout;

use crate::{note, user_with_workspace};

test_on_each_database!(
    search_uses_the_old_model_until_the_new_one_is_ready,
    a_change_of_the_model_can_be_undone,
    a_change_of_the_model_waits_for_what_uses_the_old_one,
    an_edited_record_gets_no_outdated_vector,
);

/// How many records are found by their meaning. The question has no word in common with any.
async fn found_by_meaning(tesseract: &Tesseract, access: &WorkspaceAccess) -> usize {
    tesseract.search(slice::from_ref(access), "electricity", 10).await.unwrap().len()
}

async fn changing_model(
    database: &TestDatabase,
    from: &'static str,
    to: &'static str,
) -> Tesseract {
    database.open_with(SameForAll { model: to }, vec![Box::new(SameForAll { model: from })]).await
}

async fn search_uses_the_old_model_until_the_new_one_is_ready(database: &TestDatabase) {
    let old = database.open("old").await;
    let (_, access) = user_with_workspace(&old, "Ada").await;
    old.save(&access, RecordId::generate(), note("Spare fuses are in the hall")).await.unwrap();

    let changing = changing_model(database, "old", "new").await;
    changing.save(&access, RecordId::generate(), note("Blue paint")).await.unwrap();
    assert_eq!(found_by_meaning(&changing, &access).await, 2);

    assert_eq!(changing.refresh_embeddings().await.unwrap(), 2);
    assert_eq!(found_by_meaning(&changing, &access).await, 2);
    assert_eq!(found_by_meaning(&old, &access).await, 0);

    changing.save(&access, RecordId::generate(), note("Red paint")).await.unwrap();
    assert_eq!(changing.refresh_embeddings().await.unwrap(), 0);
    assert_eq!(found_by_meaning(&changing, &access).await, 3);
}

async fn a_change_of_the_model_can_be_undone(database: &TestDatabase) {
    let old = database.open("old").await;
    let (_, access) = user_with_workspace(&old, "Ada").await;
    old.save(&access, RecordId::generate(), note("Blue paint")).await.unwrap();
    let record = old.save(&access, RecordId::generate(), note("Red paint")).await.unwrap();
    let storage = database.storage().await;
    let embedding = Embedding { model: "new", vector: &[1.0, 0.0] };
    storage.set_embedding(&record, embedding).await.unwrap();

    let undone = changing_model(database, "new", "old").await;
    assert_eq!(found_by_meaning(&undone, &access).await, 2);
    assert_eq!(undone.refresh_embeddings().await.unwrap(), 0);
    let counts = storage.embedding_counts().await.unwrap();
    assert_eq!(counts, HashMap::from([("old".to_owned(), 2)]));
}

/// Waits before each vector until the test lets it continue.
struct Paused {
    waiting: Arc<Semaphore>,
    may_continue: Arc<Semaphore>,
}

impl Paused {
    async fn vector(&self) -> Result<Vec<f32>> {
        self.waiting.add_permits(1);
        self.may_continue.acquire().await.unwrap().forget();
        Ok(vec![1.0, 0.0])
    }
}

#[async_trait]
impl Embedder for Paused {
    fn model(&self) -> &str {
        "old"
    }

    async fn embed_record(&self, _: &str) -> Result<Vec<f32>> {
        self.vector().await
    }

    async fn embed_question(&self, _: &str) -> Result<Vec<f32>> {
        self.vector().await
    }

    fn min_score(&self) -> f32 {
        0.0
    }

    fn min_note_score(&self) -> f32 {
        0.0
    }
}

async fn a_change_of_the_model_waits_for_what_uses_the_old_one(database: &TestDatabase) {
    let old = database.open("old").await;
    let (_, access) = user_with_workspace(&old, "Ada").await;
    old.save(&access, RecordId::generate(), note("Blue paint")).await.unwrap();

    let (waiting, may_continue) = (Arc::new(Semaphore::new(0)), Arc::new(Semaphore::new(0)));
    let paused = Paused { waiting: waiting.clone(), may_continue: may_continue.clone() };
    let changing = database.open_with(SameForAll { model: "new" }, vec![Box::new(paused)]).await;

    let search = found_by_meaning(&changing, &access);
    let save = changing.save(&access, RecordId::generate(), note("Red paint"));
    let change = async {
        waiting.acquire_many(2).await.unwrap().forget();
        let mut change = pin!(changing.refresh_embeddings());
        assert!(timeout(StdDuration::from_millis(300), &mut change).await.is_err());
        may_continue.add_permits(2);
        change.await.unwrap()
    };
    let (found, saved, refreshed) = tokio::join!(search, save, change);
    saved.unwrap();
    assert!(found >= 1);
    assert_eq!(refreshed, 2);
    assert_eq!(found_by_meaning(&changing, &access).await, 2);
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
