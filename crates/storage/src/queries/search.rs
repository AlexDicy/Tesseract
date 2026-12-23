use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use sqlx::QueryBuilder;
use tesseract_core::{
    Embedding, Record, RecordId, Result, SearchStorage, Similarity, WordMatch, WorkspaceId,
};
use uuid::Uuid;

use super::{
    Connection, Database, MAX_VALUES, SIMILARITY, Store, failure, push_any_of, select_records,
    vector_value,
};

#[async_trait]
impl SearchStorage for Store {
    async fn count_records(&self, workspaces: &[WorkspaceId]) -> Result<u64> {
        let mut query = QueryBuilder::<Database>::new(
            "SELECT count(*) FROM records WHERE deleted_at IS NULL AND workspace_id",
        );
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        let count: i64 = query.build_query_scalar().fetch_one(&self.pool).await.map_err(failure)?;
        Ok(count.unsigned_abs())
    }

    async fn items(&self, workspaces: &[WorkspaceId]) -> Result<HashSet<RecordId>> {
        let mut query = QueryBuilder::<Database>::new(
            "SELECT DISTINCT records.id FROM records JOIN stock ON stock.record_id = records.id
             WHERE records.deleted_at IS NULL AND records.workspace_id",
        );
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        let ids: Vec<Uuid> =
            query.build_query_scalar().fetch_all(&self.pool).await.map_err(failure)?;
        Ok(ids.into_iter().map(RecordId).collect())
    }

    async fn similarities(
        &self,
        workspaces: &[WorkspaceId],
        question: Embedding<'_>,
    ) -> Result<Vec<Similarity>> {
        let mut query = QueryBuilder::<Database>::new("SELECT records.id, ");
        query.push(SIMILARITY).push_bind(vector_value(question.vector)).push(
            ") FROM records JOIN embeddings ON embeddings.record_id = records.id
             WHERE records.deleted_at IS NULL AND embeddings.model = ",
        );
        query.push_bind(question.model).push(" AND records.workspace_id");
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        self.read_similarities(query).await
    }

    async fn word_matches(
        &self,
        workspaces: &[WorkspaceId],
        words: &[String],
    ) -> Result<Vec<WordMatch>> {
        let mut matches = Vec::new();
        for words in words.chunks(MAX_VALUES) {
            let mut query = QueryBuilder::<Database>::new(
                "SELECT word, record_id
                 FROM record_words JOIN records ON records.id = record_words.record_id
                 WHERE records.deleted_at IS NULL AND record_words.workspace_id",
            );
            push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
            query.push(" AND word");
            push_any_of(&mut query, words);
            let rows: Vec<(String, Uuid)> =
                query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
            matches.extend(
                rows.into_iter().map(|(word, id)| WordMatch { word, record: RecordId(id) }),
            );
        }
        Ok(matches)
    }

    async fn records_without_embedding(&self, model: &str, limit: u32) -> Result<Vec<Record>> {
        let mut query = select_records();
        query.push(
            "NOT EXISTS (
                 SELECT 1 FROM embeddings
                 WHERE embeddings.record_id = records.id AND embeddings.model = ",
        );
        query.push_bind(model).push(") LIMIT ").push_bind(i64::from(limit));
        self.read_records(query).await
    }

    async fn set_embedding(&self, record: &Record, embedding: Embedding<'_>) -> Result<()> {
        let mut connection = self.pool.acquire().await.map_err(failure)?;
        upsert_embedding(&mut connection, record, embedding).await
    }

    async fn embedding_counts(&self) -> Result<HashMap<String, u64>> {
        let counts: Vec<(String, i64)> =
            sqlx::query_as("SELECT model, count(*) FROM embeddings GROUP BY model")
                .fetch_all(&self.pool)
                .await
                .map_err(failure)?;
        Ok(counts.into_iter().map(|(model, count)| (model, count.unsigned_abs())).collect())
    }

    async fn delete_other_embeddings(&self, model: &str) -> Result<()> {
        sqlx::query("DELETE FROM embeddings WHERE model <> $1")
            .bind(model)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }
}

impl Store {
    /// For a query that finds the id and similarity of records.
    pub(super) async fn read_similarities(
        &self,
        mut query: QueryBuilder<Database>,
    ) -> Result<Vec<Similarity>> {
        let rows: Vec<(Uuid, f64)> =
            query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
        Ok(rows
            .into_iter()
            .map(|(id, value)| Similarity { record: RecordId(id), value: value as f32 })
            .collect())
    }
}

pub async fn insert_words(
    connection: &mut Connection,
    workspace: WorkspaceId,
    record: RecordId,
    words: &[String],
) -> Result<()> {
    for words in words.chunks(MAX_VALUES) {
        QueryBuilder::<Database>::new("INSERT INTO record_words (workspace_id, word, record_id) ")
            .push_values(words, |mut row, word| {
                row.push_bind(workspace.0).push_bind(word).push_bind(record.0);
            })
            .build()
            .execute(&mut *connection)
            .await
            .map_err(failure)?;
    }
    Ok(())
}

/// Does nothing if the record was deleted in the meantime.
pub async fn upsert_embedding(
    connection: &mut Connection,
    record: &Record,
    embedding: Embedding<'_>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO embeddings (record_id, model, vector)
         SELECT id, $1, $2 FROM records WHERE id = $3 AND updated_at = $4
         ON CONFLICT (record_id, model) DO UPDATE SET vector = excluded.vector",
    )
    .bind(embedding.model)
    .bind(vector_value(embedding.vector))
    .bind(record.id.0)
    .bind(record.updated_at)
    .execute(connection)
    .await
    .map_err(failure)?;
    Ok(())
}
